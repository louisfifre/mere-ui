//! The 3D layer: meshes, how they are drawn, and the orbit camera.

use mere_draw::ImageId;
use mere_math::Color;

pub mod camera;

pub use camera::{Orbit, TILT_LIMIT};

/// A point of a mesh. The texture coordinate is ignored by a material without an image.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct MeshId(pub u32);

/// How a mesh is drawn. Two kinds cover what the applications need: an opaque surface showing an image
/// (the land), and a flat translucent sheet (the water), which is tested against depth but does not hide
/// what is drawn after it.
#[derive(Copy, Clone, Debug)]
pub enum Material {
    Image { image: ImageId, nearest: bool },
    Flat { color: Color },
}
