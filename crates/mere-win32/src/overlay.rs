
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

const MAX_STEP: f32 = 0.1;

const CLASS: PCWSTR = w!("mere_overlay");

static CLOSING: AtomicBool = AtomicBool::new(false);

// A layered window that is also transparent passes presses to any process; HTTRANSPARENT only to windows of the same thread.
const CLICK_THROUGH: WINDOW_EX_STYLE =
    WINDOW_EX_STYLE(WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_NOREDIRECTIONBITMAP.0);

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
        WM_ERASEBKGND => LRESULT(1),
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

fn create(instance: HINSTANCE, title: &str, area: [i32; 4], ex_style: WINDOW_EX_STYLE) -> Result<HWND> {
    let [left, top, right, bottom] = area;
    let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let hwnd = CreateWindowExW(ex_style, CLASS, PCWSTR(wide.as_ptr()), WS_POPUP, left, top, right - left, bottom - top, None, None, Some(instance), None)?;
        // A layered window shows nothing until it is given its alpha once.
        if ex_style.contains(WS_EX_LAYERED) {
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
        }
        Ok(hwnd)
    }
}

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
        app.frame(&mut renderer, 1.0 / 60.0);
        guard.renderer = Some(renderer);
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
