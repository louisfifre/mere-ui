//! The window of an overlay: a borderless window above every other window, transparent where the frame is,
//! that the pointer goes through, never activated, so the window under it (a game) keeps the focus and every
//! click. It draws through DirectComposition, as the saver window does.
//!
//! It shows over a game in a window or a borderless window, not over a game in exclusive fullscreen: there the
//! game owns the display and no other window is composed over it. Drawing over exclusive fullscreen means
//! drawing inside the game's own frame, which no window can do.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use mere_app::{App, Event, WindowRequest};
use mere_log::observe;
use windows::Win32::Foundation::{COLORREF, E_FAIL, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, PCWSTR, Result, w};

/// Longest step handed to `App::frame`: a stall must not make a glide jump.
const MAX_STEP: f32 = 0.1;

const CLASS: PCWSTR = w!("mere_overlay");

/// Set by the window procedure on `WM_CLOSE`; read by the loop. One overlay a process, so a static does.
static CLOSING: AtomicBool = AtomicBool::new(false);

/// The styles that make the pointer go through: a layered window that is also transparent is skipped by the
/// system's hit test, so a press reaches the window under it, in any process. `WM_NCHITTEST` answering
/// `HTTRANSPARENT` would only pass it to windows of the same thread. Tool window: off the taskbar and
/// Alt+Tab. No activation: showing it or pressing through it never takes the focus from the game.
const CLICK_THROUGH: WINDOW_EX_STYLE =
    WINDOW_EX_STYLE(WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_NOREDIRECTIONBITMAP.0);

/// The primary display's whole rectangle (left, top, right, bottom) in physical pixels.
pub fn primary_display() -> Option<[i32; 4]> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(monitor, &mut info).as_bool().then(|| {
            let r = info.rcMonitor;
            [r.left, r.top, r.right, r.bottom]
        })
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // Nothing is painted by the system: no flash.
        WM_ERASEBKGND => LRESULT(1),
        // Even when something activates it (a click through the taskbar's preview), it does not keep the focus.
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_CLOSE => {
            CLOSING.store(true, Ordering::Relaxed);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn register(instance: HINSTANCE) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: CLASS,
        ..Default::default()
    };
    if unsafe { RegisterClassExW(&class) } == 0 {
        return Err(Error::from_thread());
    }
    Ok(())
}

/// Creates the hidden overlay window over `area` with `ex_style`; the class must be registered.
fn create(instance: HINSTANCE, title: &str, area: [i32; 4], ex_style: WINDOW_EX_STYLE) -> Result<HWND> {
    let [left, top, right, bottom] = area;
    let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let hwnd = CreateWindowExW(ex_style, CLASS, PCWSTR(wide.as_ptr()), WS_POPUP, left, top, right - left, bottom - top, None, None, Some(instance), None)?;
        // A layered window shows nothing until it is given its alpha once; the composed content then shows
        // with its own per-pixel alpha, the window's at 255 changing nothing.
        if ex_style.contains(WS_EX_LAYERED) {
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
        }
        Ok(hwnd)
    }
}

/// Undoes, on every way out, what `run_overlay` did.
struct Guard {
    instance: HINSTANCE,
    hwnd: Option<HWND>,
    renderer: Option<crate::Renderer>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            if let Some(hwnd) = self.hwnd {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            // Before the window: it holds the window's swap chain and composition.
            self.renderer = None;
            if let Some(hwnd) = self.hwnd {
                let _ = DestroyWindow(hwnd);
            }
            let _ = UnregisterClassW(CLASS, Some(self.instance));
        }
    }
}

/// Opens the overlay window over `area` (left, top, right, bottom, physical pixels; `primary_display` gives
/// the whole primary screen) for `app`, and runs until the application asks to close, the window is closed,
/// or the graphics device is lost. The application gets no pointer or key event: they all go through.
pub fn run_overlay(title: &str, area: [i32; 4], app: &mut dyn App) -> Result<()> {
    let [left, top, right, bottom] = area;
    if right <= left || bottom <= top {
        return Err(Error::new(E_FAIL, "the overlay's area is empty"));
    }
    let (width, height) = ((right - left) as u32, (bottom - top) as u32);
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CLOSING.store(false, Ordering::Relaxed);
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        register(instance)?;
        let mut guard = Guard { instance, hwnd: None, renderer: None };
        let hwnd = create(instance, title, area, CLICK_THROUGH)?;
        guard.hwnd = Some(hwnd);

        let scale = GetDpiForWindow(hwnd) as f32 / 96.0;
        let mut renderer = crate::Renderer::for_composition(hwnd, width, height, scale)?;
        app.start(&mut renderer);
        app.event(Event::Resized { width_px: width, height_px: height, scale });
        // Its first frame is presented before the window shows, so no empty window is ever seen.
        app.frame(&mut renderer, 1.0 / 60.0);
        guard.renderer = Some(renderer);
        // Shown without activation: the game keeps the focus.
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        let mut msg = MSG::default();
        let mut last = Instant::now();
        'run: loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'run;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if CLOSING.load(Ordering::Relaxed) {
                break;
            }
            while let Some(request) = app.take_request() {
                if request == WindowRequest::Close {
                    break 'run;
                }
            }
            let renderer = guard.renderer.as_mut().expect("the renderer is set above");
            let now = Instant::now();
            let step = now.duration_since(last).as_secs_f32().min(MAX_STEP);
            last = now;
            // Present waits for the display's refresh, which paces the loop.
            app.frame(renderer, step);
            if renderer.lost() {
                observe!(Error, "the graphics device was lost: the overlay ends");
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::WindowFromPoint;

    /// What the system's hit test finds at the centre of a shown window made with `ex_style`.
    fn found_at_centre(instance: HINSTANCE, ex_style: WINDOW_EX_STYLE) -> (HWND, HWND) {
        let area = [100, 100, 300, 300];
        let hwnd = create(instance, "overlay test", area, ex_style).expect("the window is created");
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let found = WindowFromPoint(POINT { x: 200, y: 200 });
            let _ = DestroyWindow(hwnd);
            (hwnd, found)
        }
    }

    #[test]
    fn the_pointer_goes_through_the_overlay() {
        let instance: HINSTANCE = unsafe { GetModuleHandleW(None) }.expect("module").into();
        register(instance).expect("the class is registered");
        // The same window minus the two styles that pass the pointer: the hit test must find it, else this
        // session has no desktop to test on.
        let solid = WINDOW_EX_STYLE(CLICK_THROUGH.0 & !(WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0));
        let (control, found) = found_at_centre(instance, solid);
        if found != control {
            eprintln!("skipped: no interactive desktop, the hit test does not see a topmost window");
            unsafe {
                let _ = UnregisterClassW(CLASS, Some(instance));
            }
            return;
        }
        let (overlay, found) = found_at_centre(instance, CLICK_THROUGH);
        unsafe {
            let _ = UnregisterClassW(CLASS, Some(instance));
        }
        assert_ne!(found, overlay, "the hit test stopped on the overlay");
    }
}
