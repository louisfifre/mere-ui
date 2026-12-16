
use mere_draw::ImageId;
use mere_math::Color;

pub mod camera;

pub use camera::{Orbit, TILT_LIMIT};

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct MeshId(pub u32);

#[derive(Copy, Clone, Debug)]
pub enum Material {
    Image { image: ImageId, nearest: bool },
    Flat { color: Color },
}
