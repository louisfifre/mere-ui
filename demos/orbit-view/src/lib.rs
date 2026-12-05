//! The orbit view's demo: a UV sphere seen through `Ui::orbit_view`, turned by a drag and zoomed by the wheel.
//! The planets of the game are generated at runtime and have no texture file, so the demo generates both the
//! sphere and its checker the same way: the picture needs no asset and shows every turn of the camera.

use mere_app::{App, Event, Gfx};
use mere_draw::ImageId;
use mere_layout::{Dim, Style};
use mere_math::{Rect, Vec2, Vec3};
use mere_mesh::{Material, MeshId, Orbit, Vertex};
use mere_ui::{OrbitView, Theme, Ui};
use std::f32::consts::PI;

const RADIUS: f32 = 100.0;

/// A sphere centred at the origin, y up. The seam column is stored twice so that u runs from 0 to 1. The
/// triangles are counter-clockwise seen from outside, though the renderer culls nothing.
pub fn uv_sphere(radius: f32, rings: u32, segments: u32) -> (Vec<Vertex>, Vec<u32>) {
    let mut vertices = Vec::with_capacity(((rings + 1) * (segments + 1)) as usize);
    for ring in 0..=rings {
        let v = ring as f32 / rings as f32;
        let theta = v * PI;
        for seg in 0..=segments {
            let u = seg as f32 / segments as f32;
            let phi = u * 2.0 * PI;
            vertices.push(Vertex { pos: [radius * theta.sin() * phi.cos(), radius * theta.cos(), radius * theta.sin() * phi.sin()], uv: [u, v] });
        }
    }
    let mut indices = Vec::with_capacity((rings * segments * 6) as usize);
    let row = segments + 1;
    for ring in 0..rings {
        for seg in 0..segments {
            let a = ring * row + seg;
            let b = a + row;
            let c = b + 1;
            let d = a + 1;
            indices.extend_from_slice(&[a, c, b, a, d, c]);
        }
    }
    (vertices, indices)
}

/// RGBA, an equirectangular checker of 8 columns by 4 rows in two colours.
pub fn texture(width: u32, height: u32) -> Vec<u8> {
    const A: [u8; 3] = [0x3d, 0x7a, 0x5c];
    const B: [u8; 3] = [0x2b, 0x4f, 0x8a];
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let c = if (x * 8 / width + y * 4 / height) % 2 == 0 { A } else { B };
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    rgba
}

pub struct Demo {
    ui: Ui,
    view: OrbitView,
    id: Option<mere_ui::Id>,
    size: Vec2,
}

impl Demo {
    pub fn new() -> Demo {
        let mut orbit = Orbit::new(Vec3::default(), Vec3::new(0.0, 300.0, 400.0));
        // The wheel must not carry the camera into the sphere.
        orbit.min_distance = 150.0;
        Demo { ui: Ui::new(Theme::dark()), view: OrbitView::new(orbit), id: None, size: Vec2::default() }
    }

    /// Lets the camera's glide arrive at once.
    pub fn settle(&mut self) {
        self.view.orbit.step(10.0);
    }

    pub fn eye(&self) -> Vec3 {
        self.view.orbit.eye()
    }
}

impl Default for Demo {
    fn default() -> Demo {
        Demo::new()
    }
}

impl App for Demo {
    fn start(&mut self, gfx: &mut dyn Gfx) {
        let (vertices, indices) = uv_sphere(RADIUS, 32, 64);
        gfx.upload_mesh(MeshId(1), &vertices, &indices);
        gfx.upload_image(ImageId(1), 256, 128, &texture(256, 128));
        let (w, h) = gfx.size_px();
        let s = gfx.scale();
        self.size = Vec2::new(w as f32 / s, h as f32 / s);
    }

    fn event(&mut self, event: Event) -> bool {
        if let Event::Resized { width_px, height_px, scale } = &event {
            self.size = Vec2::new(*width_px as f32 / scale, *height_px as f32 / scale);
        }
        self.ui.event(&event);
        true
    }

    fn frame(&mut self, gfx: &mut dyn Gfx, seconds: f32) -> bool {
        self.ui.begin_frame(self.size);
        let fill = Style { w: Dim::Pct(100.0), h: Dim::Pct(100.0), ..Style::default() };
        let id = self.ui.orbit_view("orbit", fill, &mut self.view).id;
        self.id = Some(id);
        let list = self.ui.end_frame().clone();
        let moving = self.view.orbit.step(seconds);
        gfx.begin(self.ui.theme().ground);
        if let Some(rect) = self.ui.rect(id).filter(|r: &Rect| r.w > 0.0 && r.h > 0.0) {
            let vp = self.view.orbit.view_proj(rect.w / rect.h);
            gfx.draw_mesh(rect, MeshId(1), &vp, Material::Image { image: ImageId(1), nearest: true });
        }
        gfx.draw_list(&list);
        gfx.end();
        moving
    }
}
