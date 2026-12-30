#![cfg_attr(windows, windows_subsystem = "windows")]

mod platform;

use platform::{
    format_duration, idle_millis, last_input_tick, local_clock_hhmmss, perform_jiggle, Config,
    JiggleOutcome, KeepAwakeGuard, Mode, Rng,
};
use std::collections::VecDeque;
use std::env;
use std::ffi::c_void;
use std::fs;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type HBITMAP = *mut c_void;
type HFONT = *mut c_void;
type HMENU = *mut c_void;
type HPEN = *mut c_void;
type HDC = *mut c_void;
type HGDIOBJ = *mut c_void;
type LPARAM = isize;
type WPARAM = usize;
type LRESULT = isize;
type WndProc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

const WS_OVERLAPPED: u32 = 0x0000_0000;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_MINIMIZEBOX: u32 = 0x0002_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_CHILD: u32 = 0x4000_0000;
const WS_TABSTOP: u32 = 0x0001_0000;
const WS_VSCROLL: u32 = 0x0020_0000;
const WS_BORDER: u32 = 0x0080_0000;

const WS_EX_CLIENTEDGE: u32 = 0x0000_0200;

const ES_LEFT: u32 = 0x0000;
const ES_MULTILINE: u32 = 0x0004;
const ES_AUTOVSCROLL: u32 = 0x0040;
const ES_READONLY: u32 = 0x0800;
const ES_NUMBER: u32 = 0x2000;
const ES_AUTOHSCROLL: u32 = 0x0080;

const BS_PUSHBUTTON: u32 = 0x0000;
const BS_DEFPUSHBUTTON: u32 = 0x0001;
const BS_AUTOCHECKBOX: u32 = 0x0003;
const BST_CHECKED: usize = 1;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;

const CBS_DROPDOWNLIST: u32 = 0x0003;
const CB_ADDSTRING: u32 = 0x0143;
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETCURSEL: u32 = 0x0147;
const CBN_SELCHANGE: u16 = 1;

const EM_SETSEL: u32 = 0x00B1;
const EM_SCROLLCARET: u32 = 0x00B7;
const EM_LIMITTEXT: u32 = 0x00C5;

const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETFONT: u32 = 0x0030;
const WM_SETICON: u32 = 0x0080;
const WM_NCDESTROY: u32 = 0x0082;
const WM_COMMAND: u32 = 0x0111;
const WM_CTLCOLORBTN: u32 = 0x0135;
const WM_CTLCOLORSTATIC: u32 = 0x0138;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_APP: u32 = 0x8000;

const WM_APP_UPDATE: u32 = WM_APP + 1;
const WM_APP_TRAY: u32 = WM_APP + 2;

const SIZE_MINIMIZED: usize = 1;
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;
const ICON_SMALL: usize = 0;
const ICON_BIG: usize = 1;
const GWLP_USERDATA: i32 = -21;
const SPI_GETWORKAREA: u32 = 0x0030;
const IDC_ARROW: usize = 32512;
const MB_OK: u32 = 0x0000_0000;
const MB_ICONWARNING: u32 = 0x0000_0030;

const NIM_ADD: u32 = 0x0000_0000;
const NIM_MODIFY: u32 = 0x0000_0001;
const NIM_DELETE: u32 = 0x0000_0002;
const NIF_MESSAGE: u32 = 0x0000_0001;
const NIF_ICON: u32 = 0x0000_0002;
const NIF_TIP: u32 = 0x0000_0004;

const MF_STRING: u32 = 0x0000_0000;
const MF_SEPARATOR: u32 = 0x0000_0800;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_BOTTOMALIGN: u32 = 0x0020;

const TRANSPARENT: i32 = 1;
const SRCCOPY: u32 = 0x00CC_0020;
const PS_SOLID: i32 = 0;
const DEFAULT_CHARSET: u8 = 1;
const CLEARTYPE_QUALITY: u8 = 5;
const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;
const DT_LEFT: u32 = 0x0000;
const DT_CENTER: u32 = 0x0001;
const DT_VCENTER: u32 = 0x0004;
const DT_SINGLELINE: u32 = 0x0020;
const DT_END_ELLIPSIS: u32 = 0x8000;
const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;

const TRAY_ICON_ID: u32 = 1;

const ID_MODE_COMBO: usize = 101;
const ID_IDLE_EDIT: usize = 102;
const ID_MIN_INT_EDIT: usize = 103;
const ID_MAX_INT_EDIT: usize = 104;
const ID_DIST_EDIT: usize = 105;
const ID_TRAY_CHECK: usize = 106;
const ID_CLICK_CHECK: usize = 111;
const ID_START_BTN: usize = 107;
const ID_TEST_BTN: usize = 108;
const ID_HIDE_BTN: usize = 109;
const ID_LOG_EDIT: usize = 110;

const ID_TRAY_OPEN: usize = 201;
const ID_TRAY_TOGGLE: usize = 202;
const ID_TRAY_TEST: usize = 203;
const ID_TRAY_EXIT: usize = 204;

// Win32 COLORREF is 0x00BBGGRR
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const COL_BG: u32 = rgb(243, 244, 246);
const COL_CARD: u32 = rgb(255, 255, 255);
const COL_BORDER: u32 = rgb(229, 231, 235);
const COL_TEXT: u32 = rgb(17, 24, 39);
const COL_MUTED: u32 = rgb(107, 114, 128);
const COL_TRACK: u32 = rgb(229, 231, 235);

const COL_GRAY: u32 = rgb(100, 116, 139);
const COL_GRAY_BG: u32 = rgb(241, 245, 249);
const COL_BLUE: u32 = rgb(37, 99, 235);
const COL_BLUE_BG: u32 = rgb(219, 234, 254);
const COL_GREEN: u32 = rgb(22, 163, 74);
const COL_GREEN_BG: u32 = rgb(220, 252, 231);

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: HWND,
    message: u32,
    w_param: WPARAM,
    l_param: LPARAM,
    time: u32,
    pt: Point,
}

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: WndProc,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HINSTANCE,
    h_icon: HICON,
    h_cursor: HCURSOR,
    hbr_background: HBRUSH,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: HICON,
}

#[repr(C)]
struct PaintStruct {
    hdc: HDC,
    f_erase: i32,
    rc_paint: Rect,
    f_restore: i32,
    f_inc_update: i32,
    rgb_reserved: [u8; 32],
}

#[repr(C)]
struct LogFontW {
    lf_height: i32,
    lf_width: i32,
    lf_escapement: i32,
    lf_orientation: i32,
    lf_weight: i32,
    lf_italic: u8,
    lf_underline: u8,
    lf_strike_out: u8,
    lf_char_set: u8,
    lf_out_precision: u8,
    lf_clip_precision: u8,
    lf_quality: u8,
    lf_pitch_and_family: u8,
    lf_face_name: [u16; 32],
}

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    hwnd: HWND,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: HICON,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_timeout_or_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
    guid_item: Guid,
    h_balloon_icon: HICON,
}

#[repr(C)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    bmi_header: BitmapInfoHeader,
    bmi_colors: [u32; 1],
}

#[repr(C)]
struct IconInfo {
    f_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    hbm_mask: HBITMAP,
    hbm_color: HBITMAP,
}

#[repr(C)]
struct CreateStructW {
    lp_create_params: *mut c_void,
    h_instance: HINSTANCE,
    h_menu: HMENU,
    hwnd_parent: HWND,
    cy: i32,
    cx: i32,
    y: i32,
    x: i32,
    style: i32,
    lpsz_name: *const u16,
    lpsz_class: *const u16,
    dw_ex_style: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WndClassExW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        h_wnd_parent: HWND,
        h_menu: HMENU,
        h_instance: HINSTANCE,
        lp_param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    fn ShowWindow(hwnd: HWND, n_cmd_show: i32) -> i32;
    fn UpdateWindow(hwnd: HWND) -> i32;
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn GetMessageW(lp_msg: *mut Msg, hwnd: HWND, w_msg_min: u32, w_msg_max: u32) -> i32;
    fn TranslateMessage(lp_msg: *const Msg) -> i32;
    fn DispatchMessageW(lp_msg: *const Msg) -> LRESULT;
    fn PostQuitMessage(n_exit_code: i32);
    fn PostMessageW(hwnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> i32;
    fn SendMessageW(hwnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    fn LoadCursorW(h_instance: HINSTANCE, lp_cursor_name: *const u16) -> HCURSOR;
    fn BeginPaint(hwnd: HWND, lp_paint: *mut PaintStruct) -> HDC;
    fn EndPaint(hwnd: HWND, lp_paint: *const PaintStruct) -> i32;
    fn InvalidateRect(hwnd: HWND, lp_rect: *const Rect, b_erase: i32) -> i32;
    fn GetClientRect(hwnd: HWND, lp_rect: *mut Rect) -> i32;
    fn AdjustWindowRectEx(lp_rect: *mut Rect, dw_style: u32, b_menu: i32, dw_ex_style: u32) -> i32;
    fn SystemParametersInfoW(
        ui_action: u32,
        ui_param: u32,
        pv_param: *mut c_void,
        f_win_ini: u32,
    ) -> i32;
    fn GetWindowLongPtrW(hwnd: HWND, n_index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: HWND, n_index: i32, dw_new_long: isize) -> isize;
    fn SetWindowTextW(hwnd: HWND, lp_string: *const u16) -> i32;
    fn GetWindowTextW(hwnd: HWND, lp_string: *mut u16, n_max_count: i32) -> i32;
    fn EnableWindow(hwnd: HWND, b_enable: i32) -> i32;
    fn SetForegroundWindow(hwnd: HWND) -> i32;
    fn GetCursorPos(lp_point: *mut Point) -> i32;
    fn GetDpiForSystem() -> u32;
    fn DrawTextW(
        hdc: HDC,
        lp_ch_text: *const u16,
        cch_text: i32,
        lprc: *mut Rect,
        format: u32,
    ) -> i32;
    fn FillRect(hdc: HDC, lprc: *const Rect, hbr: HBRUSH) -> i32;
    fn CreateIconIndirect(piconinfo: *const IconInfo) -> HICON;
    fn DestroyIcon(h_icon: HICON) -> i32;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(
        h_menu: HMENU,
        u_flags: u32,
        u_id_new_item: usize,
        lp_new_item: *const u16,
    ) -> i32;
    fn TrackPopupMenu(
        h_menu: HMENU,
        u_flags: u32,
        x: i32,
        y: i32,
        n_reserved: i32,
        hwnd: HWND,
        prc_rect: *const Rect,
    ) -> i32;
    fn DestroyMenu(h_menu: HMENU) -> i32;
    fn MessageBoxW(hwnd: HWND, lp_text: *const u16, lp_caption: *const u16, u_type: u32) -> i32;
    fn IsWindowVisible(hwnd: HWND) -> i32;
    fn IsIconic(hwnd: HWND) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateFontIndirectW(lplf: *const LogFontW) -> HFONT;
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn CreatePen(i_style: i32, c_width: i32, color: u32) -> HPEN;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> i32;
    fn DeleteDC(hdc: HDC) -> i32;
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn CreateBitmap(
        n_width: i32,
        n_height: i32,
        n_planes: u32,
        n_bit_count: u32,
        lp_bits: *const c_void,
    ) -> HBITMAP;
    fn CreateDIBSection(
        hdc: HDC,
        lpbmi: *const BitmapInfo,
        usage: u32,
        ppv_bits: *mut *mut c_void,
        h_section: *mut c_void,
        offset: u32,
    ) -> HBITMAP;
    fn BitBlt(
        hdc: HDC,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdc_src: HDC,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> i32;
    fn RoundRect(
        hdc: HDC,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetBkColor(hdc: HDC, color: u32) -> u32;
    fn SetTextColor(hdc: HDC, color: u32) -> u32;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(dw_message: u32, lp_data: *mut NotifyIconDataW) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn copy_wide_into(dst: &mut [u16], s: &str) {
    dst.fill(0);
    let max_len = dst.len().saturating_sub(1);
    for (slot, ch) in dst.iter_mut().take(max_len).zip(s.encode_utf16()) {
        *slot = ch;
    }
}

fn scale_px(px: i32, dpi: i32) -> i32 {
    (px * dpi + 48) / 96
}

fn create_font(face: &str, px_height: i32, weight: i32) -> HFONT {
    let mut lf: LogFontW = unsafe { zeroed() };
    lf.lf_height = -px_height;
    lf.lf_weight = weight;
    lf.lf_char_set = DEFAULT_CHARSET;
    lf.lf_quality = CLEARTYPE_QUALITY;
    copy_wide_into(&mut lf.lf_face_name, face);
    unsafe { CreateFontIndirectW(&lf) }
}

fn make_circle_icon(r: u8, g: u8, b: u8) -> HICON {
    let size: i32 = 32;
    let mut bi: BitmapInfo = unsafe { zeroed() };
    bi.bmi_header.bi_size = size_of::<BitmapInfoHeader>() as u32;
    bi.bmi_header.bi_width = size;
    bi.bmi_header.bi_height = -size;
    bi.bmi_header.bi_planes = 1;
    bi.bmi_header.bi_bit_count = 32;
    bi.bmi_header.bi_compression = BI_RGB;

    let mut bits: *mut c_void = null_mut();
    let hbm_color = unsafe {
        CreateDIBSection(null_mut(), &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0)
    };
    if hbm_color.is_null() || bits.is_null() {
        return null_mut();
    }

    let pixels =
        unsafe { std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize) };
    let center = (size as f32 - 1.0) / 2.0;
    let outer_r = 14.0_f32;
    let inner_r = 5.0_f32;

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let alpha = (outer_r - dist + 0.7).clamp(0.0, 1.0);
            let idx = (y * size + x) as usize;
            if alpha <= 0.01 {
                pixels[idx] = 0;
                continue;
            }
            let dot = (inner_r - dist + 0.5).clamp(0.0, 1.0);
            let pr = ((r as f32 * (1.0 - dot) + 255.0 * dot) * alpha) as u32;
            let pg = ((g as f32 * (1.0 - dot) + 255.0 * dot) * alpha) as u32;
            let pb = ((b as f32 * (1.0 - dot) + 255.0 * dot) * alpha) as u32;
            let pa = (alpha * 255.0) as u32;
            pixels[idx] = (pa << 24) | (pr << 16) | (pg << 8) | pb;
        }
    }

    let mask_bytes = vec![0u8; ((size * size) / 8) as usize];
    let hbm_mask = unsafe { CreateBitmap(size, size, 1, 1, mask_bytes.as_ptr() as *const c_void) };
    let ii = IconInfo {
        f_icon: 1,
        x_hotspot: 0,
        y_hotspot: 0,
        hbm_mask,
        hbm_color,
    };
    let icon = unsafe { CreateIconIndirect(&ii) };
    unsafe {
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        DeleteObject(hbm_color);
    }
    icon
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Stopped,
    Waiting,
    Active,
    KeepAwake,
}

struct UiSnapshot {
    phase: Phase,
    headline: String,
    detail: String,
    progress: u32, // 0..=1000
    jiggle_count: u64,
    last_move: String,
    logs: VecDeque<String>,
}

impl Default for UiSnapshot {
    fn default() -> Self {
        Self {
            phase: Phase::Stopped,
            headline: "Stopped — press Start when ready".to_string(),
            detail: "Waits until you are idle, then moves smoothly & returns.".to_string(),
            progress: 0,
            jiggle_count: 0,
            last_move: "—".to_string(),
            logs: VecDeque::new(),
        }
    }
}

struct SharedState {
    app_alive: AtomicBool,
    running: AtomicBool,
    test_requested: AtomicBool,
    cancel_jiggle: AtomicBool,
    config: Mutex<Config>,
    snapshot: Mutex<UiSnapshot>,
    hwnd_bits: Mutex<usize>,
}

impl SharedState {
    fn notify_ui(&self) {
        let bits = *self.hwnd_bits.lock().unwrap();
        if bits != 0 {
            unsafe { PostMessageW(bits as HWND, WM_APP_UPDATE, 0, 0) };
        }
    }

    fn push_log(&self, line: String) {
        let stamped = format!("[{}] {}", local_clock_hhmmss(), line);
        let mut snap = self.snapshot.lock().unwrap();
        snap.logs.push_back(stamped);
        while snap.logs.len() > 200 {
            snap.logs.pop_front();
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    let base = env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("mouse-jiggler").join("settings.ini"))
}

fn load_config() -> Config {
    let mut cfg = Config::default();
    let Some(path) = settings_path() else {
        return cfg;
    };
    let Ok(text) = fs::read_to_string(path) else {
        return cfg;
    };
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let v = v.trim();
        match k.trim() {
            "mode" => {
                if let Ok(i) = v.parse::<i32>() {
                    cfg.mode = Mode::from_index(i);
                }
            }
            "idle_secs" => {
                if let Ok(n) = v.parse::<u64>() {
                    cfg.idle_secs = n;
                }
            }
            "min_interval_secs" => {
                if let Ok(n) = v.parse::<u64>() {
                    cfg.min_interval_secs = n;
                }
            }
            "max_interval_secs" => {
                if let Ok(n) = v.parse::<u64>() {
                    cfg.max_interval_secs = n;
                }
            }
            "distance" => {
                if let Ok(d) = v.parse::<i32>() {
                    cfg.distance = d;
                }
            }
            "minimize_to_tray" => {
                cfg.minimize_to_tray = v == "1" || v.eq_ignore_ascii_case("true");
            }
            "click_after_return" => {
                cfg.click_after_return = v == "1" || v.eq_ignore_ascii_case("true");
            }
            _ => {}
        }
    }
    cfg.normalized()
}

fn save_config(cfg: &Config) {
    let Some(path) = settings_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let body = format!(
        "mode={}\nidle_secs={}\nmin_interval_secs={}\nmax_interval_secs={}\ndistance={}\nminimize_to_tray={}\nclick_after_return={}\n",
        cfg.mode.to_index(),
        cfg.idle_secs,
        cfg.min_interval_secs,
        cfg.max_interval_secs,
        cfg.distance,
        if cfg.minimize_to_tray { 1 } else { 0 },
        if cfg.click_after_return { 1 } else { 0 }
    );
    let _ = fs::write(path, body);
}

fn worker_loop(shared: Arc<SharedState>) {
    let mut rng = Rng::seeded();
    let mut keep_awake = KeepAwakeGuard::new();
    let mut was_running = false;
    let mut idle_active = false;
    let mut last_synthetic_tick: Option<u32> = None;
    let mut wait_started_at: Option<Instant> = None;
    let mut wait_total = Duration::from_secs(20);
    let mut active_cfg = Config::default();

    while shared.app_alive.load(Ordering::SeqCst) {
        if shared.test_requested.swap(false, Ordering::SeqCst) {
            let cfg = shared.config.lock().unwrap().clone();
            shared.cancel_jiggle.store(false, Ordering::SeqCst);
            let test_cfg = if matches!(cfg.mode, Mode::KeepAwake) {
                Config {
                    mode: Mode::Jiggle,
                    ..cfg
                }
            } else {
                cfg
            };
            match perform_jiggle(&test_cfg, &mut rng, &shared.cancel_jiggle) {
                JiggleOutcome::Done {
                    start,
                    target,
                    clicked,
                } => {
                    {
                        let mut snap = shared.snapshot.lock().unwrap();
                        snap.jiggle_count += 1;
                        snap.last_move =
                            format!("({}, {}) -> ({}, {})", start.x, start.y, target.x, target.y);
                    }
                    let click_tag = if clicked { " + click" } else { "" };
                    shared.push_log(format!(
                        "Test jiggle: ({}, {}) -> ({}, {}) -> back{click_tag}",
                        start.x, start.y, target.x, target.y
                    ));
                    if idle_active {
                        thread::sleep(Duration::from_millis(60));
                        last_synthetic_tick = last_input_tick();
                    }
                }
                JiggleOutcome::Skipped(reason) => {
                    shared.push_log(format!("Test jiggle skipped ({reason})."));
                }
                JiggleOutcome::Aborted => {
                    shared.push_log("Test jiggle aborted (user moved/clicked).".to_string());
                }
            }
            shared.notify_ui();
        }

        let is_running = shared.running.load(Ordering::SeqCst);

        if is_running && !was_running {
            was_running = true;
            idle_active = false;
            last_synthetic_tick = None;
            wait_started_at = None;
            active_cfg = shared.config.lock().unwrap().clone().normalized();
            keep_awake.set(active_cfg.mode.uses_keep_awake());
            shared.push_log(format!(
                "Started ({}, idle {}s, interval {}-{}s).",
                active_cfg.mode.label(),
                active_cfg.idle_secs,
                active_cfg.min_interval_secs,
                active_cfg.max_interval_secs
            ));
            shared.notify_ui();
        } else if !is_running && was_running {
            was_running = false;
            idle_active = false;
            last_synthetic_tick = None;
            wait_started_at = None;
            keep_awake.set(false);
            {
                let mut snap = shared.snapshot.lock().unwrap();
                snap.phase = Phase::Stopped;
                snap.headline = "Stopped — press Start when ready".to_string();
                snap.detail = "Sleep settings restored. Ready to run.".to_string();
                snap.progress = 0;
            }
            shared.push_log("Stopped.".to_string());
            shared.notify_ui();
        }

        if !is_running {
            thread::sleep(Duration::from_millis(120));
            continue;
        }

        if !active_cfg.mode.uses_jiggle() {
            {
                let mut snap = shared.snapshot.lock().unwrap();
                snap.phase = Phase::KeepAwake;
                snap.headline = "Keep Awake active".to_string();
                snap.detail =
                    "Preventing sleep via SetThreadExecutionState (no cursor movement)."
                        .to_string();
                snap.progress = 1000;
            }
            shared.notify_ui();
            thread::sleep(Duration::from_millis(250));
            continue;
        }

        let Some(current_tick) = last_input_tick() else {
            thread::sleep(Duration::from_millis(250));
            continue;
        };

        if idle_active {
            if let Some(synth_tick) = last_synthetic_tick {
                if current_tick != synth_tick {
                    idle_active = false;
                    last_synthetic_tick = None;
                    wait_started_at = None;
                    shared.push_log(format!(
                        "User returned — waiting for {}s idle.",
                        active_cfg.idle_secs
                    ));
                }
            }
        }

        let idle_threshold_ms = active_cfg.idle_secs.saturating_mul(1000);
        if !idle_active {
            let ms = idle_millis().unwrap_or(0) as u64;
            if ms >= idle_threshold_ms {
                idle_active = true;
                shared.push_log(format!(
                    "Idle {}s reached — jiggle cycle active.",
                    active_cfg.idle_secs
                ));
                wait_started_at = None;
            } else {
                let remaining = ((idle_threshold_ms - ms) + 999) / 1000;
                let progress =
                    ((ms.saturating_mul(1000)) / idle_threshold_ms.max(1)).min(1000) as u32;
                let mut snap = shared.snapshot.lock().unwrap();
                snap.phase = Phase::Waiting;
                snap.headline = format!("Waiting for idle — {} left", format_duration(remaining));
                snap.detail = format!(
                    "Mode: {} · Interval: {}-{}s",
                    active_cfg.mode.label(),
                    active_cfg.min_interval_secs,
                    active_cfg.max_interval_secs
                );
                snap.progress = progress;
                drop(snap);
                shared.notify_ui();
                thread::sleep(Duration::from_millis(200));
                continue;
            }
        }

        let should_jiggle = match wait_started_at {
            None => true,
            Some(start) => start.elapsed() >= wait_total,
        };

        if should_jiggle {
            shared.cancel_jiggle.store(false, Ordering::SeqCst);
            match perform_jiggle(&active_cfg, &mut rng, &shared.cancel_jiggle) {
                JiggleOutcome::Done {
                    start,
                    target,
                    clicked,
                } => {
                    let wait_secs =
                        rng.range_u64(active_cfg.min_interval_secs, active_cfg.max_interval_secs);
                    wait_started_at = Some(Instant::now());
                    wait_total = Duration::from_secs(wait_secs);
                    {
                        let mut snap = shared.snapshot.lock().unwrap();
                        snap.jiggle_count += 1;
                        snap.last_move =
                            format!("({}, {}) -> ({}, {})", start.x, start.y, target.x, target.y);
                        snap.phase = Phase::Active;
                    }
                    let click_tag = if clicked { " + click" } else { "" };
                    shared.push_log(format!(
                        "Jiggle: ({}, {}) -> ({}, {}) -> back{click_tag} (next {}s)",
                        start.x, start.y, target.x, target.y, wait_secs
                    ));
                    thread::sleep(Duration::from_millis(60));
                    last_synthetic_tick = last_input_tick();
                }
                JiggleOutcome::Skipped(reason) => {
                    wait_started_at = Some(Instant::now());
                    wait_total = Duration::from_secs(5);
                    shared.push_log(format!("Skipped ({reason})."));
                }
                JiggleOutcome::Aborted => {
                    idle_active = false;
                    last_synthetic_tick = None;
                    wait_started_at = None;
                    if shared.running.load(Ordering::SeqCst) {
                        shared.push_log("User moved/clicked — aborted & reset timer.".to_string());
                    }
                }
            }
            shared.notify_ui();
        } else if let Some(start) = wait_started_at {
            let elapsed = start.elapsed();
            let rem_secs = wait_total.saturating_sub(elapsed).as_secs_f64().ceil() as u64;
            let progress = ((elapsed.as_millis() as u64).saturating_mul(1000)
                / (wait_total.as_millis() as u64).max(1))
            .min(1000) as u32;
            let mut snap = shared.snapshot.lock().unwrap();
            snap.phase = Phase::Active;
            snap.headline = format!("Idle active — next move in {}s", rem_secs);
            snap.detail = format!(
                "Mode: {} · Move mouse anytime to pause",
                active_cfg.mode.label()
            );
            snap.progress = progress;
            drop(snap);
            shared.notify_ui();
        }

        thread::sleep(Duration::from_millis(200));
    }

    keep_awake.set(false);
}

struct AppState {
    shared: Arc<SharedState>,
    dpi: i32,
    font_title: HFONT,
    font_sub: HFONT,
    font_ui: HFONT,
    font_ui_bold: HFONT,
    font_mono: HFONT,
    brush_bg: HBRUSH,
    brush_card: HBRUSH,
    icon_gray: HICON,
    icon_blue: HICON,
    icon_green: HICON,
    current_phase: Phase,
    tray_added: bool,
    last_log_count: usize,
    mode_combo: HWND,
    idle_edit: HWND,
    min_int_edit: HWND,
    max_int_edit: HWND,
    dist_edit: HWND,
    tray_check: HWND,
    click_check: HWND,
    start_btn: HWND,
    test_btn: HWND,
    hide_btn: HWND,
    log_edit: HWND,
    worker: Option<thread::JoinHandle<()>>,
}

impl AppState {
    fn s(&self, px: i32) -> i32 {
        scale_px(px, self.dpi)
    }

    fn phase_icon(&self, phase: Phase) -> HICON {
        match phase {
            Phase::Stopped => self.icon_gray,
            Phase::Waiting | Phase::KeepAwake => self.icon_blue,
            Phase::Active => self.icon_green,
        }
    }

    fn update_tray(&mut self, hwnd: HWND, phase: Phase, tooltip: &str) {
        let mut nid: NotifyIconDataW = unsafe { zeroed() };
        nid.cb_size = size_of::<NotifyIconDataW>() as u32;
        nid.hwnd = hwnd;
        nid.u_id = TRAY_ICON_ID;
        nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.u_callback_message = WM_APP_TRAY;
        nid.h_icon = self.phase_icon(phase);
        copy_wide_into(&mut nid.sz_tip, tooltip);

        let cmd = if self.tray_added { NIM_MODIFY } else { NIM_ADD };
        if unsafe { Shell_NotifyIconW(cmd, &mut nid) } != 0 {
            self.tray_added = true;
        }
    }

    fn remove_tray(&mut self, hwnd: HWND) {
        if !self.tray_added {
            return;
        }
        let mut nid: NotifyIconDataW = unsafe { zeroed() };
        nid.cb_size = size_of::<NotifyIconDataW>() as u32;
        nid.hwnd = hwnd;
        nid.u_id = TRAY_ICON_ID;
        unsafe { Shell_NotifyIconW(NIM_DELETE, &mut nid) };
        self.tray_added = false;
    }

    fn read_text(hwnd: HWND) -> String {
        let mut buf = [0u16; 64];
        let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
            .trim()
            .to_string()
    }

    fn read_config_from_ui(&self) -> Result<Config, String> {
        let mode_idx = unsafe { SendMessageW(self.mode_combo, CB_GETCURSEL, 0, 0) } as i32;
        let mode = Mode::from_index(mode_idx);

        let idle_secs = Self::read_text(self.idle_edit)
            .parse::<u64>()
            .map_err(|_| "Idle delay must be a positive number of seconds.".to_string())?;
        let min_int = Self::read_text(self.min_int_edit)
            .parse::<u64>()
            .map_err(|_| "Min interval must be a positive number of seconds.".to_string())?;
        let max_int = Self::read_text(self.max_int_edit)
            .parse::<u64>()
            .map_err(|_| "Max interval must be a positive number of seconds.".to_string())?;
        let dist = Self::read_text(self.dist_edit)
            .parse::<i32>()
            .map_err(|_| "Distance must be a number (1-500 pixels).".to_string())?;
        let min_to_tray =
            unsafe { SendMessageW(self.tray_check, BM_GETCHECK, 0, 0) } == BST_CHECKED as isize;
        let click_after =
            unsafe { SendMessageW(self.click_check, BM_GETCHECK, 0, 0) } == BST_CHECKED as isize;

        if idle_secs == 0 {
            return Err("Idle delay must be at least 1 second.".to_string());
        }
        if min_int == 0 || max_int < min_int {
            return Err("Ensure min interval >= 1 and max interval >= min interval.".to_string());
        }
        if !(1..=500).contains(&dist) {
            return Err("Distance must be between 1 and 500 pixels.".to_string());
        }

        Ok(Config {
            mode,
            idle_secs,
            min_interval_secs: min_int,
            max_interval_secs: max_int,
            distance: dist,
            minimize_to_tray: min_to_tray,
            click_after_return: click_after,
        }
        .normalized())
    }

    fn set_inputs_enabled(&self, enabled: bool) {
        let flag = if enabled { 1 } else { 0 };
        unsafe {
            EnableWindow(self.mode_combo, flag);
            EnableWindow(self.idle_edit, flag);
            EnableWindow(self.min_int_edit, flag);
            EnableWindow(self.max_int_edit, flag);
        }
        self.sync_distance_enabled(enabled);
    }

    fn sync_distance_enabled(&self, inputs_enabled: bool) {
        let mode_idx = unsafe { SendMessageW(self.mode_combo, CB_GETCURSEL, 0, 0) } as i32;
        let mode = Mode::from_index(mode_idx);
        let enable_dist = inputs_enabled && matches!(mode, Mode::Jiggle | Mode::Both);
        let enable_click = inputs_enabled && mode.uses_jiggle();
        unsafe {
            EnableWindow(self.dist_edit, if enable_dist { 1 } else { 0 });
            EnableWindow(self.click_check, if enable_click { 1 } else { 0 });
        }
    }

    fn toggle_start_stop(&mut self, hwnd: HWND) {
        if self.shared.running.load(Ordering::SeqCst) {
            self.shared.cancel_jiggle.store(true, Ordering::SeqCst);
            self.shared.running.store(false, Ordering::SeqCst);
            self.set_inputs_enabled(true);
            let txt = wide("Start");
            unsafe { SetWindowTextW(self.start_btn, txt.as_ptr()) };
        } else {
            match self.read_config_from_ui() {
                Ok(cfg) => {
                    save_config(&cfg);
                    *self.shared.config.lock().unwrap() = cfg;
                    self.shared.cancel_jiggle.store(false, Ordering::SeqCst);
                    self.shared.running.store(true, Ordering::SeqCst);
                    self.set_inputs_enabled(false);
                    let txt = wide("Stop");
                    unsafe { SetWindowTextW(self.start_btn, txt.as_ptr()) };
                }
                Err(msg) => {
                    let t = wide(&msg);
                    let cap = wide("Invalid settings");
                    unsafe { MessageBoxW(hwnd, t.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONWARNING) };
                }
            }
        }
    }

    fn request_test_jiggle(&mut self, hwnd: HWND) {
        if let Ok(cfg) = self.read_config_from_ui() {
            save_config(&cfg);
            if !self.shared.running.load(Ordering::SeqCst) {
                *self.shared.config.lock().unwrap() = cfg;
            }
        } else {
            let t = wide("Fix the invalid settings first before testing.");
            let cap = wide("Invalid settings");
            unsafe { MessageBoxW(hwnd, t.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONWARNING) };
            return;
        }
        self.shared.test_requested.store(true, Ordering::SeqCst);
    }

    fn refresh_ui(&mut self, hwnd: HWND) {
        let (phase, log_text_opt) = {
            let snap = self.shared.snapshot.lock().unwrap();
            let log_opt = if snap.logs.len() != self.last_log_count {
                self.last_log_count = snap.logs.len();
                let mut joined = String::new();
                for (idx, line) in snap.logs.iter().enumerate() {
                    if idx > 0 {
                        joined.push_str("\r\n");
                    }
                    joined.push_str(line);
                }
                Some(joined)
            } else {
                None
            };
            (snap.phase, log_opt)
        };

        if phase != self.current_phase {
            self.current_phase = phase;
            let icon = self.phase_icon(phase);
            unsafe {
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL, icon as LPARAM);
                SendMessageW(hwnd, WM_SETICON, ICON_BIG, icon as LPARAM);
            }
            let tip = match phase {
                Phase::Stopped => "Mouse Jiggler — Stopped",
                Phase::Waiting => "Mouse Jiggler — Waiting for idle",
                Phase::Active => "Mouse Jiggler — Active",
                Phase::KeepAwake => "Mouse Jiggler — Keep Awake",
            };
            self.update_tray(hwnd, phase, tip);
        }

        if let Some(joined) = log_text_opt {
            let w = wide(&joined);
            let len = (w.len().saturating_sub(1)) as isize;
            unsafe {
                SetWindowTextW(self.log_edit, w.as_ptr());
                SendMessageW(self.log_edit, EM_SETSEL, len as WPARAM, len);
                SendMessageW(self.log_edit, EM_SCROLLCARET, 0, 0);
            }
        }

        unsafe { InvalidateRect(hwnd, null(), 0) };
    }

    fn show_tray_menu(&mut self, hwnd: HWND) {
        let mut pt = Point { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut pt) };
        let menu = unsafe { CreatePopupMenu() };
        if menu.is_null() {
            return;
        }
        let open_txt = wide("Open Mouse Jiggler");
        let toggle_txt = wide(if self.shared.running.load(Ordering::SeqCst) {
            "Stop"
        } else {
            "Start"
        });
        let test_txt = wide("Test Jiggle");
        let exit_txt = wide("Exit");

        unsafe {
            AppendMenuW(menu, MF_STRING, ID_TRAY_OPEN, open_txt.as_ptr());
            AppendMenuW(menu, MF_STRING, ID_TRAY_TOGGLE, toggle_txt.as_ptr());
            AppendMenuW(menu, MF_STRING, ID_TRAY_TEST, test_txt.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, ID_TRAY_EXIT, exit_txt.as_ptr());
            SetForegroundWindow(hwnd);
            TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                hwnd,
                null(),
            );
            PostMessageW(hwnd, 0, 0, 0);
            DestroyMenu(menu);
        }
    }

    fn paint(&self, hwnd: HWND) {
        let mut ps: PaintStruct = unsafe { zeroed() };
        let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
        if hdc.is_null() {
            return;
        }

        let mut rc = Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe { GetClientRect(hwnd, &mut rc) };
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;

        let mem_dc = unsafe { CreateCompatibleDC(hdc) };
        let mem_bmp = unsafe { CreateCompatibleBitmap(hdc, w, h) };
        let old_bmp = unsafe { SelectObject(mem_dc, mem_bmp) };

        let snap = self.shared.snapshot.lock().unwrap();
        let phase = snap.phase;
        let headline = snap.headline.clone();
        let detail = snap.detail.clone();
        let progress = snap.progress;
        let jiggle_count = snap.jiggle_count;
        let last_move = snap.last_move.clone();
        drop(snap);

        unsafe {
            FillRect(mem_dc, &rc, self.brush_bg);
            SetBkMode(mem_dc, TRANSPARENT);
        }

        // Header bar
        let header_h = self.s(64);
        let header_rc = Rect {
            left: 0,
            top: 0,
            right: w,
            bottom: header_h,
        };
        unsafe { FillRect(mem_dc, &header_rc, self.brush_card) };
        let border_brush = unsafe { CreateSolidBrush(COL_BORDER) };
        let line_rc = Rect {
            left: 0,
            top: header_h - 1,
            right: w,
            bottom: header_h,
        };
        unsafe { FillRect(mem_dc, &line_rc, border_brush) };

        self.draw_text(
            mem_dc,
            "Mouse Jiggler",
            Rect {
                left: self.s(18),
                top: self.s(11),
                right: w - self.s(130),
                bottom: self.s(36),
            },
            self.font_title,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        self.draw_text(
            mem_dc,
            "Idle-aware keep-awake utility",
            Rect {
                left: self.s(18),
                top: self.s(35),
                right: w - self.s(130),
                bottom: self.s(54),
            },
            self.font_sub,
            COL_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let (badge_txt, badge_fg, badge_bg) = match phase {
            Phase::Stopped => ("STOPPED", COL_GRAY, COL_GRAY_BG),
            Phase::Waiting => ("WAITING", COL_BLUE, COL_BLUE_BG),
            Phase::Active => ("ACTIVE", COL_GREEN, COL_GREEN_BG),
            Phase::KeepAwake => ("KEEP AWAKE", COL_BLUE, COL_BLUE_BG),
        };
        let pill_rc = Rect {
            left: w - self.s(118),
            top: self.s(19),
            right: w - self.s(18),
            bottom: self.s(45),
        };
        self.draw_round_rect(mem_dc, pill_rc, self.s(13), badge_bg, badge_bg);
        self.draw_text(
            mem_dc,
            badge_txt,
            pill_rc,
            self.font_ui_bold,
            badge_fg,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // Status Card
        let status_card = Rect {
            left: self.s(16),
            top: self.s(78),
            right: w - self.s(16),
            bottom: self.s(168),
        };
        self.draw_round_rect(mem_dc, status_card, self.s(12), COL_CARD, COL_BORDER);

        self.draw_text(
            mem_dc,
            &headline,
            Rect {
                left: status_card.left + self.s(16),
                top: status_card.top + self.s(11),
                right: status_card.right - self.s(16),
                bottom: status_card.top + self.s(33),
            },
            self.font_ui_bold,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        self.draw_text(
            mem_dc,
            &detail,
            Rect {
                left: status_card.left + self.s(16),
                top: status_card.top + self.s(32),
                right: status_card.right - self.s(16),
                bottom: status_card.top + self.s(50),
            },
            self.font_sub,
            COL_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        let bar_rc = Rect {
            left: status_card.left + self.s(16),
            top: status_card.top + self.s(54),
            right: status_card.right - self.s(16),
            bottom: status_card.top + self.s(62),
        };
        self.draw_round_rect(mem_dc, bar_rc, self.s(4), COL_TRACK, COL_TRACK);
        if progress > 0 {
            let fill_w = ((bar_rc.right - bar_rc.left) as u64 * progress as u64 / 1000) as i32;
            let fill_w = fill_w.max(self.s(8)).min(bar_rc.right - bar_rc.left);
            let fill_rc = Rect {
                left: bar_rc.left,
                top: bar_rc.top,
                right: bar_rc.left + fill_w,
                bottom: bar_rc.bottom,
            };
            self.draw_round_rect(mem_dc, fill_rc, self.s(4), badge_fg, badge_fg);
        }

        let metrics = format!("Jiggles: {jiggle_count}     ·     Last: {last_move}");
        self.draw_text(
            mem_dc,
            &metrics,
            Rect {
                left: status_card.left + self.s(16),
                top: status_card.top + self.s(66),
                right: status_card.right - self.s(16),
                bottom: status_card.bottom - self.s(6),
            },
            self.font_sub,
            COL_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // Settings Card background
        let settings_card = Rect {
            left: self.s(16),
            top: self.s(182),
            right: w - self.s(16),
            bottom: self.s(386),
        };
        self.draw_round_rect(mem_dc, settings_card, self.s(12), COL_CARD, COL_BORDER);

        let label_x = self.s(32);
        let label_r = self.s(188);
        self.draw_text(
            mem_dc,
            "Mode",
            Rect {
                left: label_x,
                top: self.s(196),
                right: label_r,
                bottom: self.s(220),
            },
            self.font_ui,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        self.draw_text(
            mem_dc,
            "Idle delay (seconds)",
            Rect {
                left: label_x,
                top: self.s(229),
                right: label_r,
                bottom: self.s(253),
            },
            self.font_ui,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        self.draw_text(
            mem_dc,
            "Interval min / max (s)",
            Rect {
                left: label_x,
                top: self.s(262),
                right: label_r,
                bottom: self.s(286),
            },
            self.font_ui,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        self.draw_text(
            mem_dc,
            "to",
            Rect {
                left: self.s(270),
                top: self.s(262),
                right: self.s(304),
                bottom: self.s(286),
            },
            self.font_ui,
            COL_MUTED,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        self.draw_text(
            mem_dc,
            "Max distance (px)",
            Rect {
                left: label_x,
                top: self.s(295),
                right: label_r,
                bottom: self.s(319),
            },
            self.font_ui,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        self.draw_text(
            mem_dc,
            "ACTIVITY LOG",
            Rect {
                left: self.s(18),
                top: self.s(444),
                right: w - self.s(18),
                bottom: self.s(462),
            },
            self.font_ui_bold,
            COL_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        unsafe {
            DeleteObject(border_brush);
            BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
            SelectObject(mem_dc, old_bmp);
            DeleteObject(mem_bmp);
            DeleteDC(mem_dc);
            EndPaint(hwnd, &ps);
        }
    }

    fn draw_round_rect(&self, hdc: HDC, rc: Rect, radius: i32, fill: u32, stroke: u32) {
        unsafe {
            let brush = CreateSolidBrush(fill);
            let pen = CreatePen(PS_SOLID, 1, stroke);
            let old_b = SelectObject(hdc, brush);
            let old_p = SelectObject(hdc, pen);
            RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
            SelectObject(hdc, old_b);
            SelectObject(hdc, old_p);
            DeleteObject(brush);
            DeleteObject(pen);
        }
    }

    fn draw_text(
        &self,
        hdc: HDC,
        text: &str,
        mut rc: Rect,
        font: HFONT,
        color: u32,
        flags: u32,
    ) {
        let w = wide(text);
        unsafe {
            let old_f = SelectObject(hdc, font);
            SetTextColor(hdc, color);
            DrawTextW(hdc, w.as_ptr(), -1, &mut rc, flags);
            SelectObject(hdc, old_f);
        }
    }

    fn create_controls(&mut self, hwnd: HWND, hinst: HINSTANCE, initial: &Config) {
        let combo_cls = wide("COMBOBOX");
        let edit_cls = wide("EDIT");
        let btn_cls = wide("BUTTON");
        let empty = wide("");

        unsafe {
            self.mode_combo = CreateWindowExW(
                0,
                combo_cls.as_ptr(),
                empty.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST,
                self.s(196),
                self.s(196),
                self.s(190),
                self.s(140),
                hwnd,
                ID_MODE_COMBO as HMENU,
                hinst,
                null_mut(),
            );
            for label in [
                "Jiggle (smooth curve)",
                "Micro nudge (1-3 px)",
                "Keep awake only",
                "Both (jiggle + keep awake)",
            ] {
                let item = wide(label);
                SendMessageW(self.mode_combo, CB_ADDSTRING, 0, item.as_ptr() as LPARAM);
            }
            SendMessageW(
                self.mode_combo,
                CB_SETCURSEL,
                initial.mode.to_index() as WPARAM,
                0,
            );

            let idle_txt = wide(&initial.idle_secs.to_string());
            self.idle_edit = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                edit_cls.as_ptr(),
                idle_txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_LEFT | ES_NUMBER,
                self.s(196),
                self.s(229),
                self.s(76),
                self.s(24),
                hwnd,
                ID_IDLE_EDIT as HMENU,
                hinst,
                null_mut(),
            );

            let min_txt = wide(&initial.min_interval_secs.to_string());
            self.min_int_edit = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                edit_cls.as_ptr(),
                min_txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_LEFT | ES_NUMBER,
                self.s(196),
                self.s(262),
                self.s(72),
                self.s(24),
                hwnd,
                ID_MIN_INT_EDIT as HMENU,
                hinst,
                null_mut(),
            );

            let max_txt = wide(&initial.max_interval_secs.to_string());
            self.max_int_edit = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                edit_cls.as_ptr(),
                max_txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_LEFT | ES_NUMBER,
                self.s(306),
                self.s(262),
                self.s(80),
                self.s(24),
                hwnd,
                ID_MAX_INT_EDIT as HMENU,
                hinst,
                null_mut(),
            );

            let dist_txt = wide(&initial.distance.to_string());
            self.dist_edit = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                edit_cls.as_ptr(),
                dist_txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_LEFT | ES_NUMBER,
                self.s(196),
                self.s(295),
                self.s(76),
                self.s(24),
                hwnd,
                ID_DIST_EDIT as HMENU,
                hinst,
                null_mut(),
            );

            let tray_txt = wide("Hide to system tray when minimized");
            self.tray_check = CreateWindowExW(
                0,
                btn_cls.as_ptr(),
                tray_txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX,
                self.s(32),
                self.s(328),
                self.s(320),
                self.s(22),
                hwnd,
                ID_TRAY_CHECK as HMENU,
                hinst,
                null_mut(),
            );
            if initial.minimize_to_tray {
                SendMessageW(self.tray_check, BM_SETCHECK, BST_CHECKED, 0);
            }

            let click_txt = wide("Left-click after return (keep cursor on empty area)");
            self.click_check = CreateWindowExW(
                0,
                btn_cls.as_ptr(),
                click_txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX,
                self.s(32),
                self.s(353),
                self.s(356),
                self.s(22),
                hwnd,
                ID_CLICK_CHECK as HMENU,
                hinst,
                null_mut(),
            );
            if initial.click_after_return {
                SendMessageW(self.click_check, BM_SETCHECK, BST_CHECKED, 0);
            }

            let start_txt = wide("Start");
            self.start_btn = CreateWindowExW(
                0,
                btn_cls.as_ptr(),
                start_txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON,
                self.s(16),
                self.s(398),
                self.s(158),
                self.s(36),
                hwnd,
                ID_START_BTN as HMENU,
                hinst,
                null_mut(),
            );

            let test_txt = wide("Test Jiggle");
            self.test_btn = CreateWindowExW(
                0,
                btn_cls.as_ptr(),
                test_txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                self.s(182),
                self.s(398),
                self.s(110),
                self.s(36),
                hwnd,
                ID_TEST_BTN as HMENU,
                hinst,
                null_mut(),
            );

            let hide_txt = wide("Hide to Tray");
            self.hide_btn = CreateWindowExW(
                0,
                btn_cls.as_ptr(),
                hide_txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                self.s(300),
                self.s(398),
                self.s(104),
                self.s(36),
                hwnd,
                ID_HIDE_BTN as HMENU,
                hinst,
                null_mut(),
            );

            self.log_edit = CreateWindowExW(
                0,
                edit_cls.as_ptr(),
                empty.as_ptr(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_BORDER
                    | WS_VSCROLL
                    | ES_MULTILINE
                    | ES_READONLY
                    | ES_AUTOVSCROLL
                    | ES_AUTOHSCROLL,
                self.s(16),
                self.s(464),
                self.s(388),
                self.s(104),
                hwnd,
                ID_LOG_EDIT as HMENU,
                hinst,
                null_mut(),
            );
            SendMessageW(self.log_edit, EM_LIMITTEXT, 65_536, 0);

            for ctrl in [
                self.mode_combo,
                self.idle_edit,
                self.min_int_edit,
                self.max_int_edit,
                self.dist_edit,
                self.tray_check,
                self.click_check,
                self.test_btn,
                self.hide_btn,
            ] {
                SendMessageW(ctrl, WM_SETFONT, self.font_ui as WPARAM, 1);
            }
            SendMessageW(self.start_btn, WM_SETFONT, self.font_ui_bold as WPARAM, 1);
            SendMessageW(self.log_edit, WM_SETFONT, self.font_mono as WPARAM, 1);
        }

        self.sync_distance_enabled(true);
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        unsafe {
            for f in [
                self.font_title,
                self.font_sub,
                self.font_ui,
                self.font_ui_bold,
                self.font_mono,
            ] {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
            if !self.brush_bg.is_null() {
                DeleteObject(self.brush_bg);
            }
            if !self.brush_card.is_null() {
                DeleteObject(self.brush_card);
            }
            for ic in [self.icon_gray, self.icon_blue, self.icon_green] {
                if !ic.is_null() {
                    DestroyIcon(ic);
                }
            }
        }
    }
}

unsafe fn get_state(hwnd: HWND) -> *mut AppState {
    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(l_param as *const CreateStructW);
            let state_ptr = cs.lp_create_params as *mut AppState;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
            let st = &mut *state_ptr;
            *st.shared.hwnd_bits.lock().unwrap() = hwnd as usize;

            let initial = st.shared.config.lock().unwrap().clone();
            st.create_controls(hwnd, cs.h_instance, &initial);
            st.update_tray(hwnd, Phase::Stopped, "Mouse Jiggler — Stopped");
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, st.icon_gray as LPARAM);
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, st.icon_gray as LPARAM);

            st.shared
                .push_log("Ready. Configure settings and click Start.".to_string());
            st.refresh_ui(hwnd);

            let shared_bg = Arc::clone(&st.shared);
            st.worker = Some(thread::spawn(move || worker_loop(shared_bg)));
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let ptr = get_state(hwnd);
            if !ptr.is_null() {
                (*ptr).paint(hwnd);
                return 0;
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let ptr = get_state(hwnd);
            if !ptr.is_null() {
                let st = &*ptr;
                let ctrl = l_param as HWND;
                let hdc = w_param as HDC;
                if ctrl == st.tray_check || ctrl == st.click_check || ctrl == st.log_edit {
                    SetBkColor(hdc, COL_CARD);
                    SetTextColor(hdc, COL_TEXT);
                    return st.brush_card as LRESULT;
                }
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_COMMAND => {
            let ptr = get_state(hwnd);
            if ptr.is_null() {
                return 0;
            }
            let st = &mut *ptr;
            let id = w_param & 0xFFFF;
            let code = ((w_param >> 16) & 0xFFFF) as u16;
            match id {
                ID_START_BTN | ID_TRAY_TOGGLE => st.toggle_start_stop(hwnd),
                ID_TEST_BTN | ID_TRAY_TEST => st.request_test_jiggle(hwnd),
                ID_HIDE_BTN => {
                    ShowWindow(hwnd, SW_HIDE);
                }
                ID_MODE_COMBO if code == CBN_SELCHANGE => {
                    let enabled = !st.shared.running.load(Ordering::SeqCst);
                    st.sync_distance_enabled(enabled);
                }
                ID_TRAY_OPEN => {
                    ShowWindow(hwnd, SW_SHOW);
                    if IsIconic(hwnd) != 0 {
                        ShowWindow(hwnd, SW_RESTORE);
                    }
                    SetForegroundWindow(hwnd);
                }
                ID_TRAY_EXIT => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_SIZE => {
            let ptr = get_state(hwnd);
            if !ptr.is_null() && w_param == SIZE_MINIMIZED {
                let st = &*ptr;
                let min_to_tray =
                    SendMessageW(st.tray_check, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                if min_to_tray {
                    ShowWindow(hwnd, SW_HIDE);
                }
            }
            0
        }
        WM_APP_UPDATE => {
            let ptr = get_state(hwnd);
            if !ptr.is_null() {
                (*ptr).refresh_ui(hwnd);
            }
            0
        }
        WM_APP_TRAY => {
            let ptr = get_state(hwnd);
            if ptr.is_null() {
                return 0;
            }
            let st = &mut *ptr;
            let evt = (l_param as u32) & 0xFFFF;
            if evt == WM_LBUTTONDBLCLK || evt == WM_LBUTTONUP {
                if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_SHOW);
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
            } else if evt == WM_RBUTTONUP {
                st.show_tray_menu(hwnd);
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let ptr = get_state(hwnd);
            if !ptr.is_null() {
                let st = &mut *ptr;
                if let Ok(cfg) = st.read_config_from_ui() {
                    save_config(&cfg);
                }
                st.shared.cancel_jiggle.store(true, Ordering::SeqCst);
                st.shared.running.store(false, Ordering::SeqCst);
                st.shared.app_alive.store(false, Ordering::SeqCst);
                *st.shared.hwnd_bits.lock().unwrap() = 0;
                st.remove_tray(hwnd);
                if let Some(handle) = st.worker.take() {
                    let _ = handle.join();
                }
            }
            PostQuitMessage(0);
            0
        }
        WM_NCDESTROY => {
            let ptr = get_state(hwnd);
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

fn main() {
    unsafe {
        let hinst = GetModuleHandleW(null());
        let class_name = wide("MouseJigglerMainWindow");
        let title = wide("Mouse Jiggler");

        let icon_gray = make_circle_icon(100, 116, 139);
        let icon_blue = make_circle_icon(37, 99, 235);
        let icon_green = make_circle_icon(22, 163, 74);

        let wc = WndClassExW {
            cb_size: size_of::<WndClassExW>() as u32,
            style: 0x0003, // CS_HREDRAW | CS_VREDRAW
            lpfn_wnd_proc: wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: icon_gray,
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            hbr_background: null_mut(),
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: icon_gray,
        };
        if RegisterClassExW(&wc) == 0 {
            return;
        }

        let initial_cfg = load_config();
        let shared = Arc::new(SharedState {
            app_alive: AtomicBool::new(true),
            running: AtomicBool::new(false),
            test_requested: AtomicBool::new(false),
            cancel_jiggle: AtomicBool::new(false),
            config: Mutex::new(initial_cfg),
            snapshot: Mutex::new(UiSnapshot::default()),
            hwnd_bits: Mutex::new(0),
        });

        let mut work = Rect {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 720,
        };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as *mut c_void, 0);

        let dpi = (GetDpiForSystem() as i32).max(96);
        let state = Box::new(AppState {
            shared,
            dpi,
            font_title: create_font("Segoe UI", scale_px(20, dpi), FW_BOLD),
            font_sub: create_font("Segoe UI", scale_px(12, dpi), FW_NORMAL),
            font_ui: create_font("Segoe UI", scale_px(13, dpi), FW_NORMAL),
            font_ui_bold: create_font("Segoe UI", scale_px(12, dpi), FW_SEMIBOLD),
            font_mono: create_font("Consolas", scale_px(11, dpi), FW_NORMAL),
            brush_bg: CreateSolidBrush(COL_BG),
            brush_card: CreateSolidBrush(COL_CARD),
            icon_gray,
            icon_blue,
            icon_green,
            current_phase: Phase::Stopped,
            tray_added: false,
            last_log_count: 0,
            mode_combo: null_mut(),
            idle_edit: null_mut(),
            min_int_edit: null_mut(),
            max_int_edit: null_mut(),
            dist_edit: null_mut(),
            tray_check: null_mut(),
            click_check: null_mut(),
            start_btn: null_mut(),
            test_btn: null_mut(),
            hide_btn: null_mut(),
            log_edit: null_mut(),
            worker: None,
        });

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut win_rc = Rect {
            left: 0,
            top: 0,
            right: scale_px(420, dpi),
            bottom: scale_px(584, dpi),
        };
        AdjustWindowRectEx(&mut win_rc, style, 0, 0);
        let win_w = win_rc.right - win_rc.left;
        let win_h = win_rc.bottom - win_rc.top;
        let pos_x = work.left + ((work.right - work.left) - win_w) / 2;
        let pos_y = work.top + ((work.bottom - work.top) - win_h) / 2;

        let state_ptr = Box::into_raw(state);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            pos_x,
            pos_y,
            win_w,
            win_h,
            null_mut(),
            null_mut(),
            hinst,
            state_ptr as *mut c_void,
        );
        if hwnd.is_null() {
            drop(Box::from_raw(state_ptr));
            return;
        }

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: Msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
