//! A sphere coloured from one card of a JSON card file, seen through `Ui::orbit_view`. The texture comes from
//! the card's words (`colours`), read by a reduced JSON reader (`card`).

pub mod card;
pub mod colours;

use mere_app::{App, Event, Gfx};
use mere_draw::ImageId;
use mere_layout::{Dim, Style};
use mere_math::{Rect, Vec2, Vec3};
use mere_mesh::{Material, MeshId, Orbit, Vertex};
use mere_ui::{OrbitView, Theme, Ui};
use std::f32::consts::PI;

const RADIUS: f32 = 100.0;
pub const TEX_W: u32 = 512;
pub const TEX_H: u32 = 256;

/// The card of `name` (the first when `None`) in a card file's text.
pub fn pick_card(text: &str, name: Option<&str>) -> Result<card::Json, String> {
    let root = card::parse(text)?;
    let cards = root.get("cards").and_then(card::Json::as_arr).ok_or("no \"cards\" array")?;
    match name {
        None => cards.first().cloned().ok_or_else(|| "the card file has no card".to_string()),
        Some(n) => cards
            .iter()
            .find(|c| c.get("name").and_then(card::Json::as_str) == Some(n))
            .cloned()
            .ok_or_else(|| format!("no card named `{n}`")),
    }
}

/// A sphere centred at the origin, y up. The seam column is stored twice so that u runs from 0 to 1.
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

pub struct Demo {
    ui: Ui,
    view: OrbitView,
    id: Option<mere_ui::Id>,
    size: Vec2,
    texture: Vec<u8>,
}

impl Demo {
    pub fn new(texture: Vec<u8>) -> Demo {
        let mut orbit = Orbit::new(Vec3::default(), Vec3::new(0.0, 300.0, 400.0));
        // The wheel must not carry the camera into the sphere.
        orbit.min_distance = 150.0;
        // A planet has no ground to keep above, so the camera may also look from under its equator.
        orbit.set_tilt(-mere_mesh::TILT_LIMIT, mere_mesh::TILT_LIMIT);
        Demo { ui: Ui::new(Theme::dark()), view: OrbitView::new(orbit), id: None, size: Vec2::default(), texture }
    }

    /// Lets the camera's glide arrive at once.
    pub fn settle(&mut self) {
        self.view.orbit.step(10.0);
    }
}

impl App for Demo {
    fn start(&mut self, gfx: &mut dyn Gfx) {
        let (vertices, indices) = uv_sphere(RADIUS, 32, 64);
        gfx.upload_mesh(MeshId(1), &vertices, &indices);
        gfx.upload_image(ImageId(1), TEX_W, TEX_H, &self.texture);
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
