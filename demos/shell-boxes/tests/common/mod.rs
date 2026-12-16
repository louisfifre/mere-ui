
use std::path::PathBuf;

use mere_app::Gfx;
use mere_draw::DrawList;
use mere_math::Color;
use mere_win32::Renderer;

pub fn write_picture(list: &DrawList, w: u32, h: u32, name: &str) -> PathBuf {
    let mut r = Renderer::offscreen(w, h, 1.0).expect("offscreen renderer");
    r.begin(Color::hex(0x101214));
    r.draw_list(list);
    r.end();
    let rgba = r.read_rgba().unwrap();
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, mere_png::encode(w, h, &rgba)).unwrap();
    println!("wrote {}", path.display());
    assert!(rgba.chunks(4).any(|p| p[..3] != rgba[..3]), "{name} is one colour");
    path
}
