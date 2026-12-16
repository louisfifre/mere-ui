
pub fn hash(a: u64, b: u64) -> u64 {
    let mut z = (a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15)).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn unit(h: u64) -> f32 {
    (h >> 40) as f32 / 16_777_216.0
}

pub fn range(h: u64, lo: f32, hi: f32) -> f32 {
    lo + unit(h) * (hi - lo)
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn noise(seed: u64, x: f32, y: f32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (x0, y0) = (fx as i64, fy as i64);
    let (tx, ty) = (smoothstep(0.0, 1.0, x - fx), smoothstep(0.0, 1.0, y - fy));
    let corner = |dx: i64, dy: i64| unit(hash(seed, hash((x0 + dx) as u64, (y0 + dy) as u64)));
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * tx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * tx;
    top + (bottom - top) * ty
}

// Wellons' lowbias32: 32-bit only, because GLSL has wrapping 32-bit integer products, not 64-bit ones.
pub fn mix32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

pub fn hash32(seed: u32, x: u32, y: u32) -> u32 {
    mix32(seed ^ mix32(x ^ mix32(y)))
}

pub fn unit32(h: u32) -> f32 {
    (h >> 8) as f32 / 16_777_216.0
}

pub fn noise32(seed: u32, x: f32, y: f32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (x0, y0) = (fx as u32, fy as u32);
    let (tx, ty) = (smoothstep(0.0, 1.0, x - fx), smoothstep(0.0, 1.0, y - fy));
    let corner = |dx: u32, dy: u32| unit32(hash32(seed, x0.wrapping_add(dx), y0.wrapping_add(dy)));
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * tx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * tx;
    top + (bottom - top) * ty
}
