
mod clipboard;
mod fonts;
mod icon;
mod ime;
mod overlay;
mod place;
mod process;
mod renderer;
mod saver;
mod scheme;
mod window;

pub use clipboard::SystemClipboard;
pub use icon::Icon;
pub use overlay::{primary_display, run_overlay};
pub use place::Placement;
pub use process::SystemLauncher;
pub use renderer::Renderer;
pub use saver::{run_saver, screen_px};
pub use scheme::{reduced_motion, system_dark};
pub use window::{Frame, run, run_with};

pub fn shot(app: &mut dyn mere_app::App, width: u32, height: u32, scale: f32) -> windows::core::Result<Vec<u8>> {
    let mut r = Renderer::offscreen(width, height, scale)?;
    app.start(&mut r);
    app.event(mere_app::Event::Resized { width_px: width, height_px: height, scale });
    app.frame(&mut r, 0.0);
    r.read_rgba()
}

pub fn shot_pixel(app: &mut dyn mere_app::App, width: u32, height: u32, pixel: u32) -> windows::core::Result<Vec<u8>> {
    let scale = pixel.max(1) as f32;
    let mut r = Renderer::offscreen(width, height, scale)?;
    r.set_pixel(pixel)?;
    app.start(&mut r);
    app.event(mere_app::Event::Resized { width_px: width, height_px: height, scale });
    app.frame(&mut r, 0.0);
    r.read_rgba()
}
