//! The pointer's shapes: the system's own where Windows has one, and the two it lacks, a magnifier with a plus or a
//! minus (CSS's `zoom-in` and `zoom-out`), drawn here once per process.

use std::sync::OnceLock;

use mere_app::Cursor;
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HGDIOBJ};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

use crate::Icon;
use crate::icon::planes;

/// The system cursor for a shape that Windows has. Windows has no grab hand: the four arrows are its "can be dragged".
pub(crate) fn idc(cursor: Cursor) -> Option<PCWSTR> {
    Some(match cursor {
        Cursor::Arrow => IDC_ARROW,
        Cursor::Hand => IDC_HAND,
        Cursor::IBeam => IDC_IBEAM,
        Cursor::Crosshair => IDC_CROSS,
        Cursor::Grab => IDC_SIZEALL,
        Cursor::ResizeNS => IDC_SIZENS,
        Cursor::ResizeEW => IDC_SIZEWE,
        Cursor::ResizeNWSE => IDC_SIZENWSE,
        Cursor::ResizeNESW => IDC_SIZENESW,
        Cursor::ZoomIn | Cursor::ZoomOut => return None,
    })
}

/// The grid the magnifier is drawn on; a larger cursor is the same drawing at a larger scale.
const GRID: f32 = 32.0;
/// The lens's centre, which is also where the cursor points.
const LENS: f32 = 13.0;

/// The magnifier, `side` pixels square, RGBA with straight alpha: a white lens ringed in black, a black handle down to
/// the right, the sign in black in the lens (a minus, and its upright for a plus), a white edge outside so that it
/// shows on a black stage as on a white one.
pub(crate) fn magnifier(side: u32, plus: bool) -> Vec<u8> {
    let k = side as f32 / GRID;
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let (px, py) = ((x as f32 + 0.5) / k, (y as f32 + 0.5) / k);
            let (dx, dy) = (px - LENS, py - LENS);
            let d = (dx * dx + dy * dy).sqrt();
            // The handle: the distance to its axis, from the ring down to the corner.
            let t = (((px - 20.5) + (py - 20.5)) / 16.0).clamp(0.0, 1.0);
            let (hx, hy) = (20.5 + 8.0 * t, 20.5 + 8.0 * t);
            let h = ((px - hx).powi(2) + (py - hy).powi(2)).sqrt();
            let sign = (dy.abs() <= 1.0 && dx.abs() <= 5.0) || (plus && dx.abs() <= 1.0 && dy.abs() <= 5.0);
            let black = (d > 8.5 && d <= 10.5) || h <= 1.8 || (d <= 8.5 && sign);
            let white = d <= 11.5 || h <= 2.8;
            out.extend_from_slice(&if black {
                [0, 0, 0, 255]
            } else if white {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 0]
            });
        }
    }
    out
}

/// A cursor handle from a picture, pointing at `hot`. Kept for the process's life, as the system's own are.
fn make(rgba: Vec<u8>, side: u32, hot: u32) -> Option<HCURSOR> {
    let (bgra, mask) = planes(&Icon { rgba, side });
    let s = side as i32;
    unsafe {
        let colour = CreateBitmap(s, s, 1, 32, Some(bgra.as_ptr().cast()));
        let and = CreateBitmap(s, s, 1, 1, Some(mask.as_ptr().cast()));
        let info = ICONINFO { fIcon: false.into(), xHotspot: hot, yHotspot: hot, hbmMask: and, hbmColor: colour };
        let made = CreateIconIndirect(&info);
        let _ = DeleteObject(HGDIOBJ(colour.0));
        let _ = DeleteObject(HGDIOBJ(and.0));
        made.ok().map(|i| HCURSOR(i.0))
    }
}

/// The two magnifiers, made at the first use at the system's cursor size; a handle is kept as a number so that it
/// can live in a static.
fn zoom(plus: bool) -> Option<HCURSOR> {
    static MADE: OnceLock<[isize; 2]> = OnceLock::new();
    let made = MADE.get_or_init(|| {
        let side = (unsafe { GetSystemMetrics(SM_CXCURSOR) }.max(32) as u32).min(256);
        let hot = (LENS * side as f32 / GRID) as u32;
        [false, true].map(|p| make(magnifier(side, p), side, hot).map_or(0, |c| c.0 as isize))
    });
    match made[plus as usize] {
        0 => None,
        h => Some(HCURSOR(h as *mut std::ffi::c_void)),
    }
}

/// The handle for a shape; the arrow when a drawn one could not be made.
pub(crate) fn handle(cursor: Cursor) -> Option<HCURSOR> {
    match idc(cursor) {
        Some(id) => unsafe { LoadCursorW(None, id) }.ok(),
        None => zoom(cursor == Cursor::ZoomIn).or_else(|| unsafe { LoadCursorW(None, IDC_ARROW) }.ok()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(p: &[u8], side: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * side + x) * 4) as usize;
        [p[i], p[i + 1], p[i + 2], p[i + 3]]
    }

    #[test]
    fn every_cursor_has_a_handle() {
        let all = [
            Cursor::Arrow, Cursor::Hand, Cursor::IBeam, Cursor::Crosshair, Cursor::Grab, Cursor::ResizeNS, Cursor::ResizeEW,
            Cursor::ResizeNWSE, Cursor::ResizeNESW, Cursor::ZoomIn, Cursor::ZoomOut,
        ];
        for c in all {
            assert!(handle(c).is_some(), "{c:?}");
        }
        assert_ne!(zoom(true).map(|c| c.0), zoom(false).map(|c| c.0), "the plus and the minus are two cursors");
    }

    #[test]
    fn the_magnifier_says_plus_or_minus() {
        let side = 32;
        let (plus, minus) = (magnifier(side, true), magnifier(side, false));
        let black = [0, 0, 0, 255];
        let white = [255, 255, 255, 255];
        // The minus's bar is in both; the upright only in the plus.
        assert_eq!(at(&plus, side, 9, 13), black);
        assert_eq!(at(&minus, side, 9, 13), black);
        assert_eq!(at(&plus, side, 13, 9), black);
        assert_eq!(at(&minus, side, 13, 9), white);
        // A clear corner, an opaque handle.
        assert_eq!(at(&plus, side, 0, 31)[3], 0);
        assert_eq!(at(&plus, side, 26, 26), black);
        // At twice the size it is the same drawing.
        let big = magnifier(64, true);
        assert_eq!(at(&big, 64, 26, 18), black);
        assert_eq!(at(&big, 64, 26, 52)[3], 0);
    }
}
