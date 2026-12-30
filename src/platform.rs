use std::f64::consts::PI;
use std::mem::size_of;
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Jiggle,
    Micro,
    KeepAwake,
    Both,
}

impl Mode {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::Micro,
            2 => Self::KeepAwake,
            3 => Self::Both,
            _ => Self::Jiggle,
        }
    }

    pub fn to_index(self) -> i32 {
        match self {
            Self::Jiggle => 0,
            Self::Micro => 1,
            Self::KeepAwake => 2,
            Self::Both => 3,
        }
    }

    pub fn uses_jiggle(self) -> bool {
        !matches!(self, Self::KeepAwake)
    }

    pub fn uses_keep_awake(self) -> bool {
        matches!(self, Self::KeepAwake | Self::Both)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Jiggle => "Jiggle",
            Self::Micro => "Micro",
            Self::KeepAwake => "Keep Awake",
            Self::Both => "Both",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub mode: Mode,
    pub idle_secs: u64,
    pub min_interval_secs: u64,
    pub max_interval_secs: u64,
    pub distance: i32,
    pub minimize_to_tray: bool,
    pub click_after_return: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: Mode::Jiggle,
            idle_secs: 120,
            min_interval_secs: 20,
            max_interval_secs: 45,
            distance: 80,
            minimize_to_tray: true,
            click_after_return: false,
        }
    }
}

impl Config {
    pub fn normalized(mut self) -> Self {
        self.idle_secs = self.idle_secs.clamp(1, 86_400);
        self.min_interval_secs = self.min_interval_secs.clamp(1, 3_600);
        self.max_interval_secs = self.max_interval_secs.clamp(self.min_interval_secs, 3_600);
        self.distance = self.distance.clamp(1, 500);
        self
    }

    pub fn effective_motion(&self) -> (i32, usize, u64, u64) {
        match self.mode {
            Mode::Micro => (3, 4, 20, 100),
            _ => (self.distance, 24, 14, 180),
        }
    }
}

pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn seeded() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        let pid = process::id() as u64;
        let ticks = tick_count() as u64;
        let mut seed = nanos ^ pid.rotate_left(17) ^ ticks.rotate_left(33);
        if seed == 0 {
            seed = 0xD1B5_4A32_D192_ED03;
        }
        let mut rng = Self { state: seed };
        for _ in 0..4 {
            rng.next_u64();
        }
        rng
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    pub fn range_u64(&mut self, min: u64, max: u64) -> u64 {
        if min >= max {
            return min;
        }
        let span = max - min + 1;
        min + (self.next_u64() % span)
    }

    pub fn range_i32(&mut self, min: i32, max: i32) -> i32 {
        if min >= max {
            return min;
        }
        let span = (max as i64 - min as i64 + 1) as u64;
        min + (self.next_u64() % span) as i32
    }

    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }
}

fn ease_in_out_cubic(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

fn quad_bezier(p0: f64, p1: f64, p2: f64, t: f64) -> f64 {
    let inv = 1.0 - t;
    inv * inv * p0 + 2.0 * inv * t * p1 + t * t * p2
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
struct LastInputInfo {
    cb_size: u32,
    dw_time: u32,
}

#[repr(C)]
struct MouseInput {
    dx: i32,
    dy: i32,
    mouse_data: u32,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
struct Input {
    input_type: u32,
    mi: MouseInput,
}

#[derive(Clone, Copy, Debug)]
pub struct VirtualScreen {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl VirtualScreen {
    pub fn right(self) -> i32 {
        self.left + self.width - 1
    }

    pub fn bottom(self) -> i32 {
        self.top + self.height - 1
    }
}

const INPUT_MOUSE: u32 = 0;
const MOUSEEVENTF_MOVE: u32 = 0x0001;
const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
const MOUSEEVENTF_VIRTUALDESK: u32 = 0x4000;
const MOUSEEVENTF_ABSOLUTE: u32 = 0x8000;

const SM_XVIRTUALSCREEN: i32 = 76;
const SM_YVIRTUALSCREEN: i32 = 77;
const SM_CXVIRTUALSCREEN: i32 = 78;
const SM_CYVIRTUALSCREEN: i32 = 79;

const VK_LBUTTON: i32 = 0x01;
const VK_RBUTTON: i32 = 0x02;
const VK_MBUTTON: i32 = 0x04;

const ES_CONTINUOUS: u32 = 0x8000_0000;
const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;

#[link(name = "user32")]
extern "system" {
    fn GetCursorPos(lp_point: *mut Point) -> i32;
    fn GetLastInputInfo(plii: *mut LastInputInfo) -> i32;
    fn GetSystemMetrics(n_index: i32) -> i32;
    fn GetAsyncKeyState(v_key: i32) -> i16;
    fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetTickCount() -> u32;
    fn SetThreadExecutionState(es_flags: u32) -> u32;
}

pub fn tick_count() -> u32 {
    unsafe { GetTickCount() }
}

pub fn last_input_tick() -> Option<u32> {
    let mut lii = LastInputInfo {
        cb_size: size_of::<LastInputInfo>() as u32,
        dw_time: 0,
    };
    let ok = unsafe { GetLastInputInfo(&mut lii) };
    if ok != 0 {
        Some(lii.dw_time)
    } else {
        None
    }
}

pub fn idle_millis() -> Option<u32> {
    let last = last_input_tick()?;
    Some(tick_count().wrapping_sub(last))
}

pub fn cursor_pos() -> Option<Point> {
    let mut pt = Point { x: 0, y: 0 };
    let ok = unsafe { GetCursorPos(&mut pt) };
    if ok != 0 {
        Some(pt)
    } else {
        None
    }
}

pub fn virtual_screen() -> VirtualScreen {
    unsafe {
        VirtualScreen {
            left: GetSystemMetrics(SM_XVIRTUALSCREEN),
            top: GetSystemMetrics(SM_YVIRTUALSCREEN),
            width: GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1),
            height: GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1),
        }
    }
}

pub fn any_mouse_button_down() -> bool {
    unsafe {
        for vk in [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON] {
            if (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 {
                return true;
            }
        }
    }
    false
}

pub fn move_cursor_abs(x: i32, y: i32, vs: VirtualScreen) -> bool {
    let clamped_x = x.clamp(vs.left, vs.right());
    let clamped_y = y.clamp(vs.top, vs.bottom());

    let norm_x =
        (((clamped_x - vs.left) as f64) * 65535.0 / ((vs.width - 1).max(1) as f64)).round() as i32;
    let norm_y =
        (((clamped_y - vs.top) as f64) * 65535.0 / ((vs.height - 1).max(1) as f64)).round() as i32;

    let input = Input {
        input_type: INPUT_MOUSE,
        mi: MouseInput {
            dx: norm_x,
            dy: norm_y,
            mouse_data: 0,
            dw_flags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
            time: 0,
            dw_extra_info: 0,
        },
    };

    let sent = unsafe { SendInput(1, &input, size_of::<Input>() as i32) };
    sent == 1
}

pub fn left_click() -> bool {
    let down = Input {
        input_type: INPUT_MOUSE,
        mi: MouseInput {
            dx: 0,
            dy: 0,
            mouse_data: 0,
            dw_flags: MOUSEEVENTF_LEFTDOWN,
            time: 0,
            dw_extra_info: 0,
        },
    };
    let up = Input {
        input_type: INPUT_MOUSE,
        mi: MouseInput {
            dx: 0,
            dy: 0,
            mouse_data: 0,
            dw_flags: MOUSEEVENTF_LEFTUP,
            time: 0,
            dw_extra_info: 0,
        },
    };

    let sent_down = unsafe { SendInput(1, &down, size_of::<Input>() as i32) };
    if sent_down != 1 {
        return false;
    }
    thread::sleep(Duration::from_millis(35));
    let sent_up = unsafe { SendInput(1, &up, size_of::<Input>() as i32) };
    sent_up == 1
}

pub struct KeepAwakeGuard {
    active: bool,
}

impl KeepAwakeGuard {
    pub fn set(&mut self, enabled: bool) {
        if enabled == self.active {
            return;
        }
        unsafe {
            if enabled {
                SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
            } else {
                SetThreadExecutionState(ES_CONTINUOUS);
            }
        }
        self.active = enabled;
    }

    pub fn new() -> Self {
        Self { active: false }
    }
}

impl Drop for KeepAwakeGuard {
    fn drop(&mut self) {
        self.set(false);
    }
}

fn user_interfered(expected: Point) -> bool {
    if any_mouse_button_down() {
        return true;
    }
    if let Some(actual) = cursor_pos() {
        if (actual.x - expected.x).abs() > 6 || (actual.y - expected.y).abs() > 6 {
            return true;
        }
    }
    false
}

fn sleep_check(total: Duration, stop_flag: &AtomicBool) -> bool {
    let deadline = Instant::now() + total;
    while !stop_flag.load(Ordering::SeqCst) {
        let now = Instant::now();
        if now >= deadline {
            return true;
        }
        thread::sleep((deadline - now).min(Duration::from_millis(20)));
    }
    false
}

pub enum JiggleOutcome {
    Done {
        start: Point,
        target: Point,
        clicked: bool,
    },
    Skipped(&'static str),
    Aborted,
}

pub fn perform_jiggle(cfg: &Config, rng: &mut Rng, cancel: &AtomicBool) -> JiggleOutcome {
    if any_mouse_button_down() {
        return JiggleOutcome::Skipped("mouse button held down");
    }

    let Some(start) = cursor_pos() else {
        return JiggleOutcome::Skipped("failed to read cursor position");
    };

    let (distance, steps, step_delay_ms, pause_ms) = cfg.effective_motion();
    let vs = virtual_screen();
    let margin = 16;
    let min_x = vs.left + margin;
    let max_x = (vs.right() - margin).max(min_x);
    let min_y = vs.top + margin;
    let max_y = (vs.bottom() - margin).max(min_y);

    let angle = rng.next_f64() * 2.0 * PI;
    let min_dist = if distance <= 5 {
        1
    } else {
        (distance / 2).max(1)
    };
    let radius = rng.range_i32(min_dist, distance) as f64;

    let mut target_x = (start.x as f64 + angle.cos() * radius).round() as i32;
    let mut target_y = (start.y as f64 + angle.sin() * radius).round() as i32;

    if target_x < min_x || target_x > max_x {
        target_x = (start.x as f64 - angle.cos() * radius).round() as i32;
    }
    if target_y < min_y || target_y > max_y {
        target_y = (start.y as f64 - angle.sin() * radius).round() as i32;
    }
    target_x = target_x.clamp(min_x, max_x);
    target_y = target_y.clamp(min_y, max_y);
    let target = Point {
        x: target_x,
        y: target_y,
    };

    let dx = (target.x - start.x) as f64;
    let dy = (target.y - start.y) as f64;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let perp_x = -dy / len;
    let perp_y = dx / len;
    let curve_amp = (len * 0.18).min(24.0);
    let offset_out = (rng.next_f64() * 2.0 - 1.0) * curve_amp;
    let offset_back = (rng.next_f64() * 2.0 - 1.0) * curve_amp;

    let mid_x = (start.x + target.x) as f64 / 2.0;
    let mid_y = (start.y + target.y) as f64 / 2.0;
    let ctrl_out_x = mid_x + perp_x * offset_out;
    let ctrl_out_y = mid_y + perp_y * offset_out;
    let ctrl_back_x = mid_x + perp_x * offset_back;
    let ctrl_back_y = mid_y + perp_y * offset_back;

    let mut expected = start;

    for i in 1..=steps {
        if cancel.load(Ordering::SeqCst) || user_interfered(expected) {
            return JiggleOutcome::Aborted;
        }
        let t = ease_in_out_cubic(i as f64 / steps as f64);
        let x = quad_bezier(start.x as f64, ctrl_out_x, target.x as f64, t).round() as i32;
        let y = quad_bezier(start.y as f64, ctrl_out_y, target.y as f64, t).round() as i32;
        if !move_cursor_abs(x, y, vs) {
            return JiggleOutcome::Skipped("SendInput failed");
        }
        expected = Point {
            x: x.clamp(vs.left, vs.right()),
            y: y.clamp(vs.top, vs.bottom()),
        };
        if !sleep_check(Duration::from_millis(step_delay_ms), cancel) {
            return JiggleOutcome::Aborted;
        }
    }

    if !sleep_check(Duration::from_millis(pause_ms), cancel) || user_interfered(expected) {
        return JiggleOutcome::Aborted;
    }

    for i in 1..=steps {
        if cancel.load(Ordering::SeqCst) || user_interfered(expected) {
            return JiggleOutcome::Aborted;
        }
        let t = ease_in_out_cubic(i as f64 / steps as f64);
        let x = quad_bezier(target.x as f64, ctrl_back_x, start.x as f64, t).round() as i32;
        let y = quad_bezier(target.y as f64, ctrl_back_y, start.y as f64, t).round() as i32;
        if !move_cursor_abs(x, y, vs) {
            return JiggleOutcome::Skipped("SendInput failed");
        }
        expected = Point {
            x: x.clamp(vs.left, vs.right()),
            y: y.clamp(vs.top, vs.bottom()),
        };
        if !sleep_check(Duration::from_millis(step_delay_ms), cancel) {
            return JiggleOutcome::Aborted;
        }
    }

    let _ = move_cursor_abs(start.x, start.y, vs);

    let mut clicked = false;
    if cfg.click_after_return {
        if !sleep_check(Duration::from_millis(40), cancel) || user_interfered(start) {
            return JiggleOutcome::Aborted;
        }
        clicked = left_click();
    }

    JiggleOutcome::Done {
        start,
        target,
        clicked,
    }
}

pub fn format_duration(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
    } else {
        format!("{:02}:{:02}", secs / 60, secs % 60)
    }
}

pub fn local_clock_hhmmss() -> String {
    #[repr(C)]
    struct SystemTimeWin {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
    }
    let mut st = SystemTimeWin {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe { GetLocalTime(&mut st) };
    format!("{:02}:{:02}:{:02}", st.hour, st.minute, st.second)
}
