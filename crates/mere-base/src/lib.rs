//! A bridge for one tag: what mere-base held now lives in five crates, one job each. Applications
//! move their imports to them; this crate then goes away.

pub use mere_draw as draw;
pub use mere_log as log;
pub use mere_math as math;
pub use mere_mesh::camera;
pub use mere_app::process;

pub use mere_log::observe;
pub use mere_math::{Color, Mat4, Rect, Vec2, Vec3};
pub use mere_draw::{Cmd, DrawList, ImageId, Weight};
pub use mere_mesh::{Material, MeshId, Orbit, Vertex};
pub use mere_app::{App, Button, Clipboard, Cursor, Edge, Event, Gfx, Hit, Ime, Key, Launcher, Mods, WindowRequest};
