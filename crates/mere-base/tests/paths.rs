// The bridge must keep every path mere-base had at 0.17.0, so that an application moves to the new crates
// at its own pace. A lost path fails this file at compile time.

#![allow(unused_imports)]

use mere_base::{App, Button, Clipboard, Cmd, Color, Cursor, DrawList, Edge, Event, Gfx, Hit, ImageId, Ime, Key};
use mere_base::{Launcher, Mat4, Material, MeshId, Mods, Orbit, Rect, Vec2, Vec3, Vertex, Weight, WindowRequest};
use mere_base::camera::Orbit as CameraOrbit;
use mere_base::draw::{Cmd as DrawCmd, DrawList as DrawDrawList, Weight as DrawWeight};
use mere_base::log::{Level, Record, add_sink, emit, stderr_sink};
use mere_base::math::{Mat4 as MathMat4, Rect as MathRect, Vec2 as MathVec2, Vec3 as MathVec3};
use mere_base::process::Launcher as ProcessLauncher;

#[test]
fn every_former_path_still_resolves() {
    let _: Option<Box<dyn App>> = None;
    let _: Option<Box<dyn Gfx>> = None;
    let _: Option<Box<dyn Clipboard>> = None;
    let _: Option<Box<dyn Launcher>> = None;
    let _: Option<Box<dyn ProcessLauncher>> = None;
    let _: Option<(Button, Cursor, Edge, Event, Hit, Ime, Key, Mods, WindowRequest)> = None;
    let _: Option<(Cmd, DrawList, Weight, DrawCmd, DrawDrawList, DrawWeight)> = None;
    let _: Option<(Color, ImageId, MeshId, Material, Vertex)> = None;
    let _: Option<(Mat4, Rect, Vec2, Vec3, MathMat4, MathRect, MathVec2, MathVec3)> = None;
    let _: Option<(Orbit, CameraOrbit)> = None;
    let _: Option<(Level, Record)> = None;
    let _ = Color::rgb8(0, 0, 0);
    let _ = Vec2::new(0.0, 0.0);
    let _ = mere_base::math::Vec2::new(0.0, 0.0);
    let _ = mere_base::draw::DrawList::default();
    let _ = Orbit::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0));
    let _ = stderr_sink(Level::Error);
    add_sink(|_: &Record| {});
    emit(Level::Debug, "bridge", format_args!("bridge"));
    mere_base::observe!(Debug, "bridge");
}
