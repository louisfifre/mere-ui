
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Instant;

use mere_app::{App, Button, Cursor, Edge, Event, Hit, Ime, Key, Mods, WindowRequest};
use mere_log::observe;
use mere_math::{Rect, Vec2};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, InvalidateRect, MONITORINFO, ScreenToClient, ValidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::Ime::ISC_SHOWUICOMPOSITIONWINDOW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TRACKMOUSEEVENT_FLAGS, TrackMouseEvent,
    VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT,
    VK_MENU, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, PCWSTR, Result, w};

use crate::place::Placement;
use crate::{Icon, Renderer};

const START_W: f32 = 1280.0;
const START_H: f32 = 800.0;
const MAX_STEP: f32 = 0.1;
const NOMINAL_STEP: f32 = 1.0 / 60.0;
const WAKE_TIMER: usize = 1;
const WM_OCCLUSION: u32 = WM_APP + 1;
const MIN_WAKE_MS: u32 = 16;

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub own: bool,
    pub min: (f32, f32),
    pub icon: Option<Icon>,
    pub place: Option<PathBuf>,
    pub hwnd_file: Option<PathBuf>,
    pub zoom: f32,
    pub pixel: u32,
}

fn zoomed(dpi: u32, zoom: f32, pixel: u32) -> f32 {
    if pixel > 0 {
        return pixel as f32;
    }
    dpi as f32 / 96.0 * if zoom > 0.0 { zoom } else { 1.0 }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Wait {
    Spin,
    Timer(u32),
    Sleep,
}

fn next_wait(moving: bool, hidden: bool, wake: Option<f32>) -> Wait {
    if moving && !hidden {
        return Wait::Spin;
    }
    match wake {
        Some(s) => Wait::Timer(((s.max(0.0) * 1000.0).ceil() as u32).max(MIN_WAKE_MS)),
        None => Wait::Sleep,
    }
}

fn hit_code(hit: Hit) -> u32 {
    match hit {
        Hit::Client => HTCLIENT,
        Hit::Caption => HTCAPTION,
        Hit::Resize(Edge::N) => HTTOP,
        Hit::Resize(Edge::S) => HTBOTTOM,
        Hit::Resize(Edge::E) => HTRIGHT,
        Hit::Resize(Edge::W) => HTLEFT,
        Hit::Resize(Edge::NW) => HTTOPLEFT,
        Hit::Resize(Edge::NE) => HTTOPRIGHT,
        Hit::Resize(Edge::SW) => HTBOTTOMLEFT,
        Hit::Resize(Edge::SE) => HTBOTTOMRIGHT,
    }
}

// Windows has no grab hand: the four arrows are its "can be dragged".
fn idc(cursor: Cursor) -> PCWSTR {
    match cursor {
        Cursor::Arrow => IDC_ARROW,
        Cursor::Hand => IDC_HAND,
        Cursor::IBeam => IDC_IBEAM,
        Cursor::Crosshair => IDC_CROSS,
        Cursor::Grab => IDC_SIZEALL,
        Cursor::ResizeNS => IDC_SIZENS,
        Cursor::ResizeEW => IDC_SIZEWE,
        Cursor::ResizeNWSE => IDC_SIZENWSE,
        Cursor::ResizeNESW => IDC_SIZENESW,
    }
}

static WINDOW: AtomicIsize = AtomicIsize::new(0);

pub(crate) fn clipboard_owner() -> Option<HWND> {
    match WINDOW.load(Ordering::Relaxed) {
        0 => None,
        h => Some(HWND(h as *mut std::ffi::c_void)),
    }
}

struct State {
    app: *mut dyn App,
    hwnd: HWND,
    renderer: Option<Renderer>,
    last_frame: Instant,
    redraw: bool,
    moving: bool,
    in_app: bool,
    queued: VecDeque<Event>,
    size_dirty: bool,
    rebuild: bool,
    held: [bool; 3],
    last_pos: Vec2,
    last_down: Option<(Button, u32, i32, i32, u8)>,
    high: Option<u16>,
    dark: bool,
    frame: Frame,
    started: bool,
    maximized: bool,
    due: bool,
    inside: bool,
    tracking: bool,
    tracking_nc: bool,
    cursor: Cursor,
    ime_on: bool,
    ime_spot: Option<Rect>,
    composing: bool,
    saved: bool,
}

impl State {
    fn busy(&self) -> bool {
        self.redraw || self.moving
    }
}

fn slot(button: Button) -> usize {
    match button {
        Button::Left => 0,
        Button::Right => 1,
        Button::Middle => 2,
    }
}

const BUTTONS: [Button; 3] = [Button::Left, Button::Right, Button::Middle];

unsafe fn call_app<R>(state: *mut State, f: impl FnOnce(&mut dyn App) -> R) -> R {
    unsafe {
        (*state).in_app = true;
        let out = f(&mut *(*state).app);
        (*state).in_app = false;
        out
    }
}

unsafe fn flush(state: *mut State) {
    unsafe {
        while !(*state).in_app {
            let Some(event) = (*state).queued.pop_front() else { break };
            if call_app(state, |app| app.event(event)) {
                (*state).redraw = true;
            }
        }
        pump(state);
    }
}

unsafe fn pump(state: *mut State) {
    unsafe {
        while !(*state).in_app {
            let Some(request) = call_app(state, |app| app.take_request()) else { break };
            let hwnd = (*state).hwnd;
            match request {
                WindowRequest::Minimize => {
                    let _ = ShowWindow(hwnd, SW_MINIMIZE);
                }
                WindowRequest::ToggleMaximize => {
                    let _ = ShowWindow(hwnd, if IsZoomed(hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
                }
                WindowRequest::Close => {
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                WindowRequest::Title(title) => {
                    let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
                    let _ = SetWindowTextW(hwnd, PCWSTR(wide.as_ptr()));
                }
            }
        }
    }
}

unsafe fn hidden(state: *mut State) -> bool {
    unsafe { IsIconic((*state).hwnd).as_bool() || (*state).renderer.as_ref().is_some_and(Renderer::occluded) }
}

unsafe fn rearm(state: *mut State) {
    unsafe {
        if (*state).in_app {
            return;
        }
        let hwnd = (*state).hwnd;
        let wake = call_app(state, |app| app.wake_in());
        match next_wait((*state).moving, hidden(state), wake) {
            Wait::Timer(ms) => {
                SetTimer(Some(hwnd), WAKE_TIMER, ms, None);
            }
            Wait::Spin | Wait::Sleep => {
                let _ = KillTimer(Some(hwnd), WAKE_TIMER);
            }
        }
    }
}

unsafe fn sync_cursor(state: *mut State) {
    unsafe {
        if !(*state).inside || (*state).in_app {
            return;
        }
        let wanted = call_app(state, |app| app.cursor());
        if wanted != (*state).cursor {
            (*state).cursor = wanted;
            if let Ok(c) = LoadCursorW(None, idc(wanted)) {
                SetCursor(Some(c));
            }
        }
    }
}

unsafe fn sync_ime(state: *mut State) {
    unsafe {
        if (*state).in_app {
            return;
        }
        let spot = call_app(state, |app| app.ime_spot());
        let hwnd = (*state).hwnd;
        match (spot, (*state).ime_on) {
            (None, false) => return,
            (None, true) => {
                if (*state).composing {
                    crate::ime::cancel(hwnd);
                }
                crate::ime::set_enabled(hwnd, false);
                (*state).ime_on = false;
                observe!(Debug, "ime off");
            }
            (Some(_), false) => {
                crate::ime::set_enabled(hwnd, true);
                (*state).ime_on = true;
                observe!(Debug, "ime on");
            }
            (Some(s), true) => {
                if (*state).ime_spot == Some(s) {
                    return;
                }
            }
        }
        (*state).ime_spot = spot;
        if let Some(s) = spot {
            let px = spot_px(s, zoomed(GetDpiForWindow(hwnd), (*state).frame.zoom, (*state).frame.pixel));
            crate::ime::place(hwnd, px);
        }
    }
}

fn spot_px(s: Rect, scale: f32) -> RECT {
    let left = (s.x * scale).round() as i32;
    RECT { left, top: (s.y * scale).round() as i32, right: left + ((s.w * scale).round() as i32).max(1), bottom: ((s.y + s.h) * scale).round() as i32 }
}

unsafe fn send(state: *mut State, event: Event) {
    unsafe {
        (*state).queued.push_back(event);
        flush(state);
    }
}

unsafe fn draw(state: *mut State) {
    unsafe {
        if (*state).in_app {
            return;
        }
        if (*state).rebuild {
            recover(state);
        }
        if let Some(r) = (*state).renderer.as_mut() {
            if r.occluded() && !IsIconic((*state).hwnd).as_bool() {
                r.still_occluded();
            }
        }
        if hidden(state) {
            (*state).redraw = false;
            (*state).moving = false;
            rearm(state);
            return;
        }
        let Some(mut renderer) = (*state).renderer.take() else {
            (*state).redraw = false;
            (*state).moving = false;
            return;
        };
        let now = Instant::now();
        let seconds = if (*state).moving { now.duration_since((*state).last_frame).as_secs_f32().min(MAX_STEP) } else { NOMINAL_STEP };
        (*state).last_frame = now;
        (*state).redraw = false;
        let moving = call_app(state, |app| app.frame(&mut renderer, seconds));
        (*state).moving = moving;
        (*state).renderer = Some(renderer);
        (*state).due = false;
        flush(state);
        settle(state);
        sync_cursor(state);
        sync_ime(state);
        rearm(state);
    }
}

unsafe fn settle(state: *mut State) {
    unsafe {
        if (*state).size_dirty && (*state).renderer.is_some() {
            (*state).size_dirty = false;
            resized(state);
        }
        recover(state);
    }
}

unsafe fn recover(state: *mut State) {
    unsafe {
        let lost = (*state).renderer.as_ref().is_some_and(Renderer::lost);
        if !lost && !(*state).rebuild {
            return;
        }
        let hwnd = (*state).hwnd;
        let (width, height, scale) = client_size(hwnd, (*state).frame.zoom, (*state).frame.pixel);
        // The old swap chain still owns the window: it must be released before a new one can be made.
        (*state).renderer = None;
        match Renderer::for_window(hwnd, width, height, scale).and_then(|mut r| r.set_pixel((*state).frame.pixel).map(|_| r)) {
            Ok(mut renderer) => {
                observe!(Warn, "graphics device lost: renderer rebuilt at {width}x{height}, application restarted");
                renderer.watch_occlusion(hwnd, WM_OCCLUSION);
                call_app(state, |app| app.start(&mut renderer));
                (*state).rebuild = false;
                (*state).renderer = Some(renderer);
                send(state, Event::Resized { width_px: width, height_px: height, scale });
                (*state).redraw = true;
                if (*state).size_dirty {
                    (*state).size_dirty = false;
                    resized(state);
                }
            }
            Err(e) => {
                observe!(Error, "graphics device lost and the renderer could not be rebuilt: {e}");
                (*state).rebuild = true;
                (*state).redraw = false;
                (*state).moving = false;
            }
        }
    }
}

unsafe fn release_all(state: *mut State) {
    unsafe {
        let held = std::mem::replace(&mut (*state).held, [false; 3]);
        if !held.contains(&true) {
            return;
        }
        let _ = ReleaseCapture();
        let pos = (*state).last_pos;
        for (button, was_held) in BUTTONS.into_iter().zip(held) {
            if was_held {
                send(state, Event::PointerUp { pos, button });
            }
        }
    }
}

struct Guard {
    instance: HINSTANCE,
    registered: bool,
    hwnd: Option<HWND>,
    state: *mut State,
    icon: Option<HICON>,
    hwnd_file: Option<PathBuf>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            if let Some(hwnd) = self.hwnd {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            if let Some(file) = &self.hwnd_file {
                let _ = std::fs::remove_file(file);
            }
            // The renderer goes before the window and the class: it holds the window's swap chain.
            if !self.state.is_null() {
                drop(Box::from_raw(self.state));
            }
            if let Some(hwnd) = self.hwnd {
                if IsWindow(Some(hwnd)).as_bool() {
                    let _ = DestroyWindow(hwnd);
                }
            }
            if let Some(icon) = self.icon {
                crate::icon::destroy(icon);
            }
            if self.registered {
                let _ = UnregisterClassW(w!("mere_window"), Some(self.instance));
            }
        }
    }
}

pub fn run(title: &str, app: &mut dyn App) -> Result<()> {
    run_with(title, app, Frame::default())
}

fn screens() -> Vec<[i32; 4]> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> windows::core::BOOL {
        let list = unsafe { &mut *(out.0 as *mut Vec<[i32; 4]>) };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            let w = info.rcWork;
            list.push([w.left, w.top, w.right, w.bottom]);
        }
        true.into()
    }
    let mut list: Vec<[i32; 4]> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut list as *mut _ as isize));
    }
    list
}

fn saved_placement(file: &Path, min: Option<(i32, i32)>) -> Option<Placement> {
    let text = std::fs::read_to_string(file).ok()?;
    let Some(p) = Placement::parse(&text) else {
        observe!(Warn, "window placement not read from {}: not a placement line", file.display());
        return None;
    };
    if !p.is_seen_on(&screens()) {
        observe!(Info, "window placement {p:?} is on no screen now: the system places the window");
        return None;
    }
    Some(match min {
        Some(min) => p.at_least(min),
        None => p,
    })
}

unsafe fn save_placement(state: *mut State) {
    unsafe {
        if (*state).saved {
            return;
        }
        (*state).saved = true;
        let Some(file) = (*state).frame.place.clone() else { return };
        let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if GetWindowPlacement((*state).hwnd, &mut wp).is_err() {
            observe!(Warn, "window placement not kept: the system gave none");
            return;
        }
        let r = wp.rcNormalPosition;
        // A minimised window that will come back maximised says so in its flags, not in its show command.
        let maximized = wp.showCmd == SW_SHOWMAXIMIZED.0 as u32 || wp.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0;
        let line = Placement { left: r.left, top: r.top, right: r.right, bottom: r.bottom, maximized }.to_line();
        if let Err(e) = std::fs::write(&file, line) {
            observe!(Warn, "window placement not written to {}: {e}", file.display());
        }
    }
}

pub fn run_with(title: &str, app: &mut dyn App, frame: Frame) -> Result<()> {
    unsafe {
        // Per monitor v2: the real pixel size and a message on a move to another screen; fails harmlessly when a manifest chose.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("mere_window"),
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return Err(Error::from_thread());
        }
        let mut guard = Guard { instance, registered: true, hwnd: None, state: std::ptr::null_mut(), icon: None, hwnd_file: None };

        let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("mere_window"),
            PCWSTR(wide.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(instance),
            None,
        )?;
        guard.hwnd = Some(hwnd);
        WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
        if let Some(icon) = frame.icon.as_ref() {
            if !icon.is_valid() {
                observe!(Warn, "window icon ignored: {} bytes are not a {side}x{side} RGBA square", icon.rgba.len(), side = icon.side);
            } else {
                match crate::icon::make(icon) {
                    Ok(h) => {
                        crate::icon::set(hwnd, h);
                        guard.icon = Some(h);
                    }
                    Err(e) => observe!(Warn, "window icon not made: {e}"),
                }
            }
        }
        if let Some(file) = frame.hwnd_file.as_ref() {
            match std::fs::write(file, (hwnd.0 as isize).to_string()) {
                Ok(()) => guard.hwnd_file = Some(file.clone()),
                Err(e) => observe!(Warn, "window handle not written to {}: {e}", file.display()),
            }
        }

        let app: *mut dyn App = std::mem::transmute::<&mut dyn App, &'static mut dyn App>(app);
        let state = Box::into_raw(Box::new(State {
            app,
            hwnd,
            renderer: None,
            last_frame: Instant::now(),
            redraw: false,
            moving: false,
            in_app: false,
            queued: VecDeque::new(),
            size_dirty: false,
            rebuild: false,
            held: [false; 3],
            last_pos: Vec2::new(0.0, 0.0),
            last_down: None,
            high: None,
            dark: crate::scheme::system_dark(),
            frame,
            started: false,
            maximized: false,
            due: false,
            inside: false,
            tracking: false,
            tracking_nc: false,
            cursor: Cursor::Arrow,
            ime_on: true,
            ime_spot: None,
            composing: false,
            saved: false,
        }));
        guard.state = state;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
        crate::ime::set_enabled(hwnd, false);
        (*state).ime_on = false;

        let dpi = GetDpiForWindow(hwnd);
        let scale = zoomed(dpi, (*state).frame.zoom, (*state).frame.pixel);
        let mut rect = RECT { left: 0, top: 0, right: (START_W * scale) as i32, bottom: (START_H * scale) as i32 };
        if (*state).frame.own {
            SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER)?;
            // One pixel of extended frame keeps the system's shadow around a window with no border.
            let margins = MARGINS { cxLeftWidth: 1, cxRightWidth: 1, cyTopHeight: 1, cyBottomHeight: 1 };
            if let Err(e) = DwmExtendFrameIntoClientArea(hwnd, &margins) {
                observe!(Warn, "frame shadow not kept: {e}");
            }
        } else {
            AdjustWindowRectExForDpi(&mut rect, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), dpi)?;
        }
        SetWindowPos(hwnd, None, 0, 0, rect.right - rect.left, rect.bottom - rect.top, SWP_NOMOVE | SWP_NOZORDER)?;

        let (width, height, scale) = client_size(hwnd, (*state).frame.zoom, (*state).frame.pixel);
        let mut renderer = Renderer::for_window(hwnd, width, height, scale)?;
        renderer.set_pixel((*state).frame.pixel)?;
        renderer.watch_occlusion(hwnd, WM_OCCLUSION);
        call_app(state, |app| app.start(&mut renderer));
        (*state).renderer = Some(renderer);
        (*state).size_dirty = false;
        (*state).started = true;
        send(state, Event::Resized { width_px: width, height_px: height, scale });
        send(state, Event::Window { maximized: (*state).maximized });
        (*state).redraw = true;
        let min = min_track(hwnd, &(*state).frame);
        match (*state).frame.place.as_deref().and_then(|f| saved_placement(f, min)) {
            Some(p) => {
                let wp = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    showCmd: if p.maximized { SW_SHOWMAXIMIZED.0 as u32 } else { SW_SHOWNORMAL.0 as u32 },
                    rcNormalPosition: RECT { left: p.left, top: p.top, right: p.right, bottom: p.bottom },
                    ..Default::default()
                };
                if SetWindowPlacement(hwnd, &wp).is_err() {
                    observe!(Warn, "window placement not applied: the window opens where the system puts it");
                    let _ = ShowWindow(hwnd, SW_SHOW);
                }
            }
            None => {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
        }

        message_loop(state)
    }
}

unsafe fn message_loop(state: *mut State) -> Result<()> {
    let mut msg = MSG::default();
    loop {
        if unsafe { (*state).busy() } {
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        } else {
            match unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 {
                0 => return Ok(()),
                -1 => return Err(Error::from_thread()),
                _ => unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                },
            }
        }
        if unsafe { (*state).busy() } {
            unsafe { draw(state) };
        }
    }
}

fn min_track(hwnd: HWND, frame: &Frame) -> Option<(i32, i32)> {
    if frame.min == (0.0, 0.0) {
        return None;
    }
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let s = zoomed(dpi, frame.zoom, frame.pixel);
    let mut rect = RECT { left: 0, top: 0, right: (frame.min.0 * s).ceil() as i32, bottom: (frame.min.1 * s).ceil() as i32 };
    if !frame.own {
        let _ = unsafe { AdjustWindowRectExForDpi(&mut rect, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), dpi) };
    }
    Some((rect.right - rect.left, rect.bottom - rect.top))
}
fn client_size(hwnd: HWND, zoom: f32, pixel: u32) -> (u32, u32, f32) {
    let mut rect = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut rect);
        (rect.right.max(0) as u32, rect.bottom.max(0) as u32, zoomed(GetDpiForWindow(hwnd), zoom, pixel))
    }
}

fn track(hwnd: HWND, flags: TRACKMOUSEEVENT_FLAGS) -> bool {
    let mut request = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: flags, hwndTrack: hwnd, dwHoverTime: 0 };
    unsafe { TrackMouseEvent(&mut request) }.is_ok()
}

fn halves(lparam: LPARAM) -> (i32, i32) {
    ((lparam.0 & 0xffff) as u16 as i16 as i32, ((lparam.0 >> 16) & 0xffff) as u16 as i16 as i32)
}

fn point(lparam: LPARAM, scale: f32) -> Vec2 {
    let (x, y) = halves(lparam);
    Vec2::new(x as f32 / scale, y as f32 / scale)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
    if state.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let zoom = unsafe { (*state).frame.zoom };
    let pixel = unsafe { (*state).frame.pixel };
    let scale = || zoomed(unsafe { GetDpiForWindow(hwnd) }, zoom, pixel);

    unsafe {
        match msg {
            WM_NCCALCSIZE if (*state).frame.own => {
                if wparam.0 != 0 && IsZoomed(hwnd).as_bool() {
                    let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                    let dpi = GetDpiForWindow(hwnd);
                    let pad = GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    let (dx, dy) = (GetSystemMetricsForDpi(SM_CXFRAME, dpi) + pad, GetSystemMetricsForDpi(SM_CYFRAME, dpi) + pad);
                    let r = &mut params.rgrc[0];
                    r.left += dx;
                    r.right -= dx;
                    r.top += dy;
                    r.bottom -= dy;
                }
                LRESULT(0)
            }
            WM_NCHITTEST if (*state).frame.own => {
                if (*state).in_app {
                    return LRESULT(HTCLIENT as isize);
                }
                let (x, y) = halves(lparam);
                let mut p = POINT { x, y };
                let _ = ScreenToClient(hwnd, &mut p);
                let s = scale();
                let hit = call_app(state, |app| app.hit(Vec2::new(p.x as f32 / s, p.y as f32 / s)));
                LRESULT(hit_code(hit) as isize)
            }
            WM_SETCURSOR => {
                if (lparam.0 & 0xffff) as u32 == HTCLIENT {
                    let shape = if (*state).in_app { (*state).cursor } else { call_app(state, |app| app.cursor()) };
                    (*state).cursor = shape;
                    if let Ok(c) = LoadCursorW(None, idc(shape)) {
                        SetCursor(Some(c));
                    }
                    return LRESULT(1);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_GETMINMAXINFO => {
                if let Some((w, h)) = min_track(hwnd, &(*state).frame) {
                    let info = &mut *(lparam.0 as *mut MINMAXINFO);
                    info.ptMinTrackSize.x = w;
                    info.ptMinTrackSize.y = h;
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_SIZE => {
                let kind = wparam.0 as u32;
                if kind != SIZE_MINIMIZED {
                    if kind == SIZE_MAXIMIZED || kind == SIZE_RESTORED {
                        let now = kind == SIZE_MAXIMIZED;
                        if now != (*state).maximized {
                            (*state).maximized = now;
                            if (*state).started {
                                send(state, Event::Window { maximized: now });
                            }
                        }
                    }
                    (*state).redraw = true;
                    resized(state);
                }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == WAKE_TIMER => {
                let _ = KillTimer(Some(hwnd), WAKE_TIMER);
                if hidden(state) {
                    if call_app(state, |app| app.tick()) {
                        (*state).due = true;
                    }
                    pump(state);
                    rearm(state);
                } else {
                    (*state).redraw = true;
                }
                LRESULT(0)
            }
            WM_OCCLUSION => {
                let seen = (*state).renderer.as_mut().is_some_and(|r| !r.still_occluded());
                if seen && !IsIconic(hwnd).as_bool() {
                    (*state).redraw = true;
                }
                LRESULT(0)
            }
            WM_DPICHANGED => {
                // WM_DPICHANGED: the proposed rectangle keeps the size in device-independent pixels; taking it stops the jump.
                let suggested = *(lparam.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                resized(state);
                LRESULT(0)
            }
            WM_PAINT => {
                draw(state);
                let _ = ValidateRect(Some(hwnd), None);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_MOUSEMOVE => {
                let pos = point(lparam, scale());
                (*state).last_pos = pos;
                (*state).inside = true;
                if !(*state).tracking {
                    (*state).tracking = track(hwnd, TME_LEAVE);
                }
                send(state, Event::PointerMoved { pos });
                LRESULT(0)
            }
            WM_NCMOUSEMOVE => {
                let (x, y) = halves(lparam);
                let mut p = POINT { x, y };
                let _ = ScreenToClient(hwnd, &mut p);
                let s = scale();
                let pos = Vec2::new(p.x as f32 / s, p.y as f32 / s);
                (*state).last_pos = pos;
                (*state).inside = false;
                if !(*state).tracking_nc {
                    (*state).tracking_nc = track(hwnd, TME_LEAVE | TME_NONCLIENT);
                }
                send(state, Event::PointerMoved { pos });
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_MOUSELEAVE => {
                (*state).tracking = false;
                (*state).inside = false;
                send(state, Event::PointerLeft);
                LRESULT(0)
            }
            WM_NCMOUSELEAVE => {
                (*state).tracking_nc = false;
                send(state, Event::PointerLeft);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
                let pos = point(lparam, scale());
                let button = button(msg);
                (*state).last_pos = pos;
                (*state).held[slot(button)] = true;
                SetCapture(hwnd);
                let (x, y) = halves(lparam);
                let clicks = count_click(state, button, GetMessageTime() as u32, x, y);
                send(state, Event::PointerDown { pos, button, clicks });
                LRESULT(0)
            }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
                let pos = point(lparam, scale());
                let button = button(msg);
                (*state).last_pos = pos;
                (*state).held[slot(button)] = false;
                if !(*state).held.contains(&true) {
                    let _ = ReleaseCapture();
                }
                send(state, Event::PointerUp { pos, button });
                LRESULT(0)
            }
            WM_CAPTURECHANGED | WM_CANCELMODE => {
                release_all(state);
                if msg == WM_CAPTURECHANGED { LRESULT(0) } else { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_MOUSEWHEEL => {
                // Unlike the other mouse messages, the wheel reports the position on the screen.
                let (x, y) = halves(lparam);
                let mut p = POINT { x, y };
                let _ = ScreenToClient(hwnd, &mut p);
                let s = scale();
                let delta = ((wparam.0 >> 16) & 0xffff) as u16 as i16 as f32 / 120.0;
                send(state, Event::Wheel { pos: Vec2::new(p.x as f32 / s, p.y as f32 / s), delta });
                LRESULT(0)
            }
            WM_CLOSE => {
                send(state, Event::CloseRequested);
                save_placement(state);
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let down = |k: VIRTUAL_KEY| GetKeyState(k.0 as i32) < 0;
                let (ctrl, shift, alt) = (down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU));
                match key_of(wparam.0 as u16, ctrl && !alt) {
                    Some(key) => {
                        send(state, Event::Key { key, mods: Mods { ctrl, shift } });
                        LRESULT(0)
                    }
                    None => DefWindowProcW(hwnd, msg, wparam, lparam),
                }
            }
            WM_IME_SETCONTEXT => {
                let lparam = if wparam.0 != 0 { LPARAM(lparam.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize)) } else { lparam };
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_IME_STARTCOMPOSITION => {
                (*state).composing = true;
                if let Some(s) = (*state).ime_spot {
                    crate::ime::place(hwnd, spot_px(s, scale()));
                }
                send(state, Event::Ime(Ime::Start));
                // Not DefWindowProcW: it would open the system's own composition window.
                LRESULT(0)
            }
            WM_IME_COMPOSITION => {
                for ime in crate::ime::on_composition(hwnd, lparam.0) {
                    send(state, Event::Ime(ime));
                }
                // Not DefWindowProcW: it turns the result string into WM_CHAR and types the text twice.
                LRESULT(0)
            }
            WM_IME_ENDCOMPOSITION => {
                (*state).composing = false;
                send(state, Event::Ime(Ime::End));
                LRESULT(0)
            }
            WM_CHAR => {
                if let Some(ch) = char_of(state, wparam.0 as u16) {
                    send(state, Event::Char { ch });
                }
                LRESULT(0)
            }
            WM_SETTINGCHANGE => {
                if lparam.0 != 0 {
                    let mut len = 0;
                    let name = lparam.0 as *const u16;
                    while *name.add(len) != 0 {
                        len += 1;
                    }
                    if crate::scheme::is_scheme_change(std::slice::from_raw_parts(name, len)) {
                        let dark = crate::scheme::system_dark();
                        if dark != (*state).dark {
                            (*state).dark = dark;
                            send(state, Event::Scheme { dark });
                        }
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_DESTROY => {
                save_placement(state);
                if let Some(file) = (*state).frame.hwnd_file.as_ref() {
                    let _ = std::fs::remove_file(file);
                }
                WINDOW.store(0, Ordering::Relaxed);
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

unsafe fn count_click(state: *mut State, button: Button, time: u32, x: i32, y: i32) -> u8 {
    unsafe {
        let count = match (*state).last_down {
            Some((b, t, lx, ly, n))
                if button == Button::Left
                    && b == button
                    && time.wrapping_sub(t) <= GetDoubleClickTime()
                    && (x - lx).abs() <= GetSystemMetrics(SM_CXDOUBLECLK) / 2
                    && (y - ly).abs() <= GetSystemMetrics(SM_CYDOUBLECLK) / 2 =>
            {
                (n + 1).min(3)
            }
            _ => 1,
        };
        (*state).last_down = Some((button, time, x, y, count));
        count
    }
}

fn key_of(vk: u16, shortcut: bool) -> Option<Key> {
    Some(match VIRTUAL_KEY(vk) {
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_BACK => Key::Backspace,
        VK_DELETE => Key::Delete,
        VK_RETURN => Key::Enter,
        VK_ESCAPE => Key::Escape,
        VK_TAB => Key::Tab,
        // VK_PROCESSKEY (0xE5): the input method owns this key, whatever physical key it was.
        VIRTUAL_KEY(0xE5) => return None,
        VIRTUAL_KEY(0x41) if shortcut => Key::A,
        VIRTUAL_KEY(0x43) if shortcut => Key::C,
        VIRTUAL_KEY(0x56) if shortcut => Key::V,
        VIRTUAL_KEY(0x58) if shortcut => Key::X,
        VIRTUAL_KEY(0x5A) if shortcut => Key::Z,
        _ => return None,
    })
}

unsafe fn char_of(state: *mut State, unit: u16) -> Option<char> {
    unsafe {
        if (0xD800..=0xDBFF).contains(&unit) {
            (*state).high = Some(unit);
            return None;
        }
        let high = (*state).high.take();
        let ch = match high {
            Some(h) if (0xDC00..=0xDFFF).contains(&unit) => char::decode_utf16([h, unit]).next()?.ok()?,
            _ => char::from_u32(unit as u32)?,
        };
        (ch >= ' ' && ch != '\x7f').then_some(ch)
    }
}

fn button(msg: u32) -> Button {
    match msg {
        WM_LBUTTONDOWN | WM_LBUTTONUP => Button::Left,
        WM_RBUTTONDOWN | WM_RBUTTONUP => Button::Right,
        _ => Button::Middle,
    }
}

unsafe fn resized(state: *mut State) {
    unsafe {
        let hwnd = (*state).hwnd;
        let Some(mut renderer) = (*state).renderer.take() else {
            (*state).size_dirty = true;
            return;
        };
        let (width, height, scale) = client_size(hwnd, (*state).frame.zoom, (*state).frame.pixel);
        let result = renderer.resize(width, height, scale);
        (*state).renderer = Some(renderer);
        if let Err(e) = result {
            observe!(Error, "resize to {width}x{height} failed: {e}");
            recover(state);
            return;
        }
        send(state, Event::Resized { width_px: width, height_px: height, scale });
        (*state).redraw = true;
        let _ = InvalidateRect(Some(hwnd), None, false);
        if (*state).size_dirty && (*state).renderer.is_some() {
            (*state).size_dirty = false;
            resized(state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_multiplies_the_display_scale_and_zero_means_one() {
        assert_eq!(zoomed(96, 0.0, 0), 1.0);
        assert_eq!(zoomed(144, 0.0, 0), 1.5);
        assert_eq!(zoomed(96, 1.25, 0), 1.25);
        assert_eq!(zoomed(192, 1.5, 0), 3.0);
    }

    #[test]
    fn an_integer_scale_is_the_scale_whatever_the_display() {
        assert_eq!(zoomed(144, 1.25, 2), 2.0);
        assert_eq!(zoomed(96, 0.0, 3), 3.0);
    }

    #[test]
    fn the_input_methods_process_key_is_not_a_key_of_ours() {
        assert_eq!(key_of(0xE5, false), None);
        assert_eq!(key_of(0xE5, true), None);
    }

    #[test]
    fn hit_codes_are_the_systems() {
        let cases = [
            (Hit::Client, HTCLIENT),
            (Hit::Caption, HTCAPTION),
            (Hit::Resize(Edge::N), HTTOP),
            (Hit::Resize(Edge::S), HTBOTTOM),
            (Hit::Resize(Edge::E), HTRIGHT),
            (Hit::Resize(Edge::W), HTLEFT),
            (Hit::Resize(Edge::NW), HTTOPLEFT),
            (Hit::Resize(Edge::NE), HTTOPRIGHT),
            (Hit::Resize(Edge::SW), HTBOTTOMLEFT),
            (Hit::Resize(Edge::SE), HTBOTTOMRIGHT),
        ];
        for (hit, code) in cases {
            assert_eq!(hit_code(hit), code, "{hit:?}");
        }
        assert_eq!([HTCLIENT, HTCAPTION, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT], [1, 2, 10, 11, 12, 13, 14, 15, 16, 17]);
    }

    #[test]
    fn every_cursor_has_its_system_shape() {
        let cases = [
            (Cursor::Arrow, IDC_ARROW),
            (Cursor::Hand, IDC_HAND),
            (Cursor::IBeam, IDC_IBEAM),
            (Cursor::Crosshair, IDC_CROSS),
            (Cursor::Grab, IDC_SIZEALL),
            (Cursor::ResizeNS, IDC_SIZENS),
            (Cursor::ResizeEW, IDC_SIZEWE),
            (Cursor::ResizeNWSE, IDC_SIZENWSE),
            (Cursor::ResizeNESW, IDC_SIZENESW),
        ];
        for (cursor, want) in cases {
            assert_eq!(idc(cursor), want, "{cursor:?}");
            assert!(unsafe { LoadCursorW(None, idc(cursor)) }.is_ok(), "{cursor:?}");
        }
    }

    #[test]
    fn the_loop_never_spins_on_a_window_nobody_sees() {
        assert_eq!(next_wait(true, false, None), Wait::Spin);
        assert_eq!(next_wait(true, false, Some(0.5)), Wait::Spin);
        assert_eq!(next_wait(true, true, None), Wait::Sleep);
        assert_eq!(next_wait(true, true, Some(1.0)), Wait::Timer(1000));
        assert_eq!(next_wait(false, false, Some(0.1)), Wait::Timer(100));
        assert_eq!(next_wait(false, false, Some(0.0)), Wait::Timer(MIN_WAKE_MS));
        assert_eq!(next_wait(false, true, Some(0.001)), Wait::Timer(MIN_WAKE_MS));
        assert_eq!(next_wait(false, false, None), Wait::Sleep);
        assert_eq!(next_wait(false, true, None), Wait::Sleep);
    }
}