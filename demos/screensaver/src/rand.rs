//! A seeded source with no state.
//!
//! The frame must be a pure function of its inputs, so every random choice is a hash of the seed and an
//! index, never a running generator: any time can be asked for in any order and gives the same answer.

/// splitmix64's finaliser over `a` mixed with `b`, so that two small indices do not give related outputs.
pub fn hash(a: u64, b: u64) -> u64 {
    let mut z = (a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15)).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A number in [0, 1) from the top 24 bits, which an `f32` holds exactly (1.0 is never reached).
pub fn unit(h: u64) -> f32 {
    (h >> 40) as f32 / 16_777_216.0
}

pub fn range(h: u64, lo: f32, hi: f32) -> f32 {
    lo + unit(h) * (hi - lo)
}

/// Clamped Hermite step from 0 at `e0` to 1 at `e1`; the one definition the crate uses.
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Value noise in [0, 1]: a hashed value at each integer corner, blended smoothly, so that nearby
/// places get nearby values (the patches that spread fast or slow).
pub fn noise(seed: u64, x: f32, y: f32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (x0, y0) = (fx as i64, fy as i64);
    let (tx, ty) = (smoothstep(0.0, 1.0, x - fx), smoothstep(0.0, 1.0, y - fy));
    let corner = |dx: i64, dy: i64| unit(hash(seed, hash((x0 + dx) as u64, (y0 + dy) as u64)));
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * tx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * tx;
    top + (bottom - top) * ty
}

/// A 32-bit integer hash (Wellons' lowbias32), for what a shader must compute too: GLSL has 32-bit integers
/// with wrapping products, not 64-bit ones.
pub fn mix32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// `seed`, `x` and `y` hashed into one 32-bit value.
pub fn hash32(seed: u32, x: u32, y: u32) -> u32 {
    mix32(seed ^ mix32(x ^ mix32(y)))
}

/// A number in [0, 1) from the top 24 bits of a 32-bit hash.
pub fn unit32(h: u32) -> f32 {
    (h >> 8) as f32 / 16_777_216.0
}

/// `noise` on the 32-bit hash, for `x` and `y` of 0 or more: the same value a shader computes.
pub fn noise32(seed: u32, x: f32, y: f32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (x0, y0) = (fx as u32, fy as u32);
    let (tx, ty) = (smoothstep(0.0, 1.0, x - fx), smoothstep(0.0, 1.0, y - fy));
    let corner = |dx: u32, dy: u32| unit32(hash32(seed, x0.wrapping_add(dx), y0.wrapping_add(dy)));
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * tx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * tx;
    top + (bottom - top) * ty
}
