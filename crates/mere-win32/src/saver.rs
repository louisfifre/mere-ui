//! The window of a screensaver: one borderless window over every display, above every other window,
//! transparent where the frame is, the pointer hidden, closed at the first move of the mouse, press, wheel
//! or key, wherever the focus is.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use mere_app::{App, Event, WindowRequest};
use mere_log::observe;
use windows::Win32::Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, MOUSE_MOVE_ABSOLUTE, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT, RIDEV_INPUTSINK, RIM_TYPEKEYBOARD,
    RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, PCWSTR, Result, w};

/// Longest step handed to `App::frame`: a stall must not make a glide jump.
const MAX_STEP: f32 = 0.1;

/// Set by the window procedure at the first input; read by the loop. One window a thread, so a static does.
static CLOSING: AtomicBool = AtomicBool::new(false);

thread_local! {
    // The first absolute position seen: a tablet or a remote session reports where the pointer is, not how
    // far it moved, so a move is a position that differs from the first.
    static FIRST_ABSOLUTE: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

/// One raw input, reduced to what the decision needs.
#[derive(Copy, Clone, Debug)]
enum Raw {
    Mouse { dx: i32, dy: i32, absolute: bool, buttons: u16 },
    Key { up: bool },
}

/// Whether this input wakes the screen. No threshold: the first move counts. An absolute position is not
/// judged here (it has nothing to compare with); the window procedure does it against the first one.
fn wakes(input: Raw) -> bool {
    match input {
        Raw::Key { up } => !up,
        Raw::Mouse { dx, dy, absolute, buttons } => buttons != 0 || (!absolute && (dx != 0 || dy != 0)),
    }
}

/// The bounding rectangle (left, top, right, bottom) of the screens, None when there is none.
fn union(rects: &[[i32; 4]]) -> Option<[i32; 4]> {
    rects.iter().copied().reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

/// Every monitor's whole rectangle in physical pixels (not the work area: the taskbar is covered too).
fn monitors() -> Vec<[i32; 4]> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> windows::core::BOOL {
        let list = unsafe { &mut *(out.0 as *mut Vec<[i32; 4]>) };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            let r = info.rcMonitor;
            list.push([r.left, r.top, r.right, r.bottom]);
        }
        true.into()
    }
    let mut list: Vec<[i32; 4]> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut list as *mut _ as isize));
    }
    list
}

fn close_now(hwnd: HWND) {
    CLOSING.store(true, Ordering::Relaxed);
    // At once, so the desktop returns before the loop notices.
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

/// Reads the raw input a `WM_INPUT` carries.
unsafe fn read_raw(lparam: LPARAM) -> Option<Raw> {
    unsafe {
        let handle = HRAWINPUT(lparam.0 as *mut c_void);
        let header = size_of::<RAWINPUTHEADER>() as u32;
        let mut size = 0u32;
        if GetRawInputData(handle, RID_INPUT, None, &mut size, header) != 0 || size == 0 {
            return None;
        }
        // u64 units: the buffer is aligned for RAWINPUT.
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        if GetRawInputData(handle, RID_INPUT, Some(buffer.as_mut_ptr() as *mut c_void), &mut size, header) == u32::MAX {
            return None;
        }
        let raw = &*(buffer.as_ptr() as *const RAWINPUT);
        match raw.header.dwType {
            t if t == RIM_TYPEMOUSE.0 => {
                let m = raw.data.mouse;
                Some(Raw::Mouse {
                    dx: m.lLastX,
                    dy: m.lLastY,
                    absolute: m.usFlags.0 & MOUSE_MOVE_ABSOLUTE.0 != 0,
                    buttons: m.Anonymous.Anonymous.usButtonFlags,
                })
            }
            t if t == RIM_TYPEKEYBOARD.0 => Some(Raw::Key { up: raw.data.keyboard.Flags as u32 & RI_KEY_BREAK != 0 }),
            _ => None,
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_INPUT => {
            if let Some(input) = unsafe { read_raw(lparam) } {
                let mut wake = wakes(input);
                if let Raw::Mouse { dx, dy, absolute: true, .. } = input {
                    FIRST_ABSOLUTE.with(|first| match first.get() {
                        None => first.set(Some((dx, dy))),
                        Some(p) => wake |= p != (dx, dy),
                    });
                }
                if wake {
                    close_now(hwnd);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        // A second way, should raw input fail to register. Not WM_MOUSEMOVE: the system may send one when a
        // window appears under a still pointer.
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            close_now(hwnd);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            unsafe { SetCursor(None) };
            LRESULT(1)
        }
        // Nothing is painted by the system: no flash.
        WM_ERASEBKGND => LRESULT(1),
        WM_CLOSE => {
            CLOSING.store(true, Ordering::Relaxed);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Undoes, on every way out, what `run_saver` did, in the order that shows the desktop first.
struct Guard {
    instance: HINSTANCE,
    hwnd: Option<HWND>,
    renderer: Option<crate::Renderer>,
    cursor_hidden: bool,
}

impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            if let Some(hwnd) = self.hwnd {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            // Before the window: it holds the window's swap chain and composition.
            self.renderer = None;
            if self.cursor_hidden {
                ShowCursor(true);
            }
            if let Some(hwnd) = self.hwnd {
                let _ = DestroyWindow(hwnd);
            }
            let _ = UnregisterClassW(w!("mere_saver"), Some(self.instance));
        }
    }
}

/// The width and height of the union of every display: the rectangle `run_saver` covers, so a viewer can
/// prepare the entry for the very size the saver will draw. None when no display is listed.
pub fn screen_px() -> Option<(u32, u32)> {
    // Same awareness as `run_saver`, so the sizes are physical pixels and not scaled ones.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let [left, top, right, bottom] = union(&monitors())?;
    Some(((right - left) as u32, (bottom - top) as u32))
}

/// Opens the saver window over every display for `app` and runs until the first input, a request of the
/// application to close, or the loss of the graphics device.
pub fn run_saver(title: &str, app: &mut dyn App) -> Result<()> {
    unsafe {
        // So the rectangles below are physical pixels. Fails harmlessly when already chosen.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let Some([left, top, right, bottom]) = union(&monitors()) else {
            return Err(Error::new(E_FAIL, "no display to cover"));
        };
        let (width, height) = ((right - left) as u32, (bottom - top) as u32);
        CLOSING.store(false, Ordering::Relaxed);
        FIRST_ABSOLUTE.with(|f| f.set(None));

        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        // No class cursor and no background brush: the window shows no pointer and paints nothing.
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            lpszClassName: w!("mere_saver"),
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return Err(Error::from_thread());
        }
        let mut guard = Guard { instance, hwnd: None, renderer: None, cursor_hidden: false };

        // Neither layered nor transparent to the mouse: the window must take the clicks. Tool window: off
        // the taskbar and Alt+Tab.
        let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            w!("mere_saver"),
            PCWSTR(wide.as_ptr()),
            WS_POPUP,
            left,
            top,
            width as i32,
            height as i32,
            None,
            None,
            Some(instance),
            None,
        )?;
        guard.hwnd = Some(hwnd);

        // The busy cursor of the process start ends at its first GetMessage: take one now, before the long work.
        let mut msg = MSG::default();
        PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0))?;
        if GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            DispatchMessageW(&msg);
        }

        // Sink: the window hears the devices even when it is not in the foreground.
        let devices = [0x02u16, 0x06].map(|usage| RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: usage, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd });
        if let Err(e) = RegisterRawInputDevices(&devices, size_of::<RAWINPUTDEVICE>() as u32) {
            observe!(Warn, "raw input not registered ({e}): only the window's own messages close the saver");
        }

        let scale = GetDpiForWindow(hwnd) as f32 / 96.0;
        let mut renderer = crate::Renderer::for_composition(hwnd, width, height, scale)?;
        app.start(&mut renderer);
        app.event(Event::Resized { width_px: width, height_px: height, scale });
        // Its first frame is presented before the window shows, so no empty window is ever seen.
        app.frame(&mut renderer, 1.0 / 60.0);
        guard.renderer = Some(renderer);

        let _ = ShowWindow(hwnd, SW_SHOW);
        if !SetForegroundWindow(hwnd).as_bool() {
            observe!(Warn, "the saver window did not get the foreground: the keyboard still closes it through raw input");
        }
        ShowCursor(false);
        guard.cursor_hidden = true;
        SetCursor(None);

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
                // The desktop is under the window: ending is the safe answer, a rebuild is not worth a stuck screen.
                observe!(Error, "the graphics device was lost: the saver ends");
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn union_of_one_screen_is_itself() {
        assert_eq!(union(&[[0, 0, 1920, 1080]]), Some([0, 0, 1920, 1080]));
    }

    #[test]
    fn union_of_two_side_by_side_of_different_heights() {
        assert_eq!(union(&[[0, 0, 1920, 1080], [1920, 0, 4480, 1440]]), Some([0, 0, 4480, 1440]));
    }

    #[test]
    fn union_with_negative_coordinates() {
        assert_eq!(union(&[[-1920, -200, 0, 880], [0, 0, 2560, 1440]]), Some([-1920, -200, 2560, 1440]));
    }

    #[test]
    fn union_of_none_is_none() {
        assert_eq!(union(&[]), None);
    }

    #[test]
    fn a_key_down_wakes_and_a_key_up_alone_does_not() {
        assert!(wakes(Raw::Key { up: false }));
        assert!(!wakes(Raw::Key { up: true }));
    }

    #[test]
    fn a_relative_move_wakes_at_the_first_unit() {
        assert!(wakes(Raw::Mouse { dx: 1, dy: 0, absolute: false, buttons: 0 }));
        assert!(wakes(Raw::Mouse { dx: 0, dy: -1, absolute: false, buttons: 0 }));
        assert!(!wakes(Raw::Mouse { dx: 0, dy: 0, absolute: false, buttons: 0 }));
    }

    #[test]
    fn a_button_or_wheel_wakes() {
        assert!(wakes(Raw::Mouse { dx: 0, dy: 0, absolute: false, buttons: 1 }));
        assert!(wakes(Raw::Mouse { dx: 0, dy: 0, absolute: true, buttons: 0x400 }));
    }

    #[test]
    fn an_absolute_position_alone_does_not_wake_here() {
        assert!(!wakes(Raw::Mouse { dx: 100, dy: 100, absolute: true, buttons: 0 }));
    }
}
