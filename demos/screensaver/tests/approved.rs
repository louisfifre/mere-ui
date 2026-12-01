//! The approved entry presets, held pixel for pixel: a hash over every arrival and over every shade painted at a
//! quarter, a half and three quarters of the entry. Whatever a later round adds, with its new settings at their
//! neutral value these hashes must not move.

use screensaver::variants::entry_variant;
use screensaver::{Entry, Shade};

/// FNV-1a, 64 bits.
struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn bytes(&mut self, b: &[u8]) {
        for &x in b {
            self.0 = (self.0 ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

fn fingerprint(name: &str, seed: u64) -> u64 {
    let p = entry_variant(name).unwrap().params();
    let e = Entry::new(seed, &p, 640, 360);
    let mut h = Fnv::new();
    for a in e.arrivals() {
        h.bytes(&a.to_bits().to_le_bytes());
    }
    let mut out: Vec<Shade> = Vec::new();
    for share in [0.25, 0.5, 0.75] {
        e.paint(share * e.end(), &mut out);
        for s in &out {
            h.bytes(&[s.alpha, s.grey]);
        }
    }
    h.0
}

// The first six taken at ce6b96b, before the grain pattern, the hole filling and the pressure style; the last two
// when the maintainer kept `one-bit-tight`, on 2026-12-01.
const EXPECTED: [(&str, u64, u64); 8] = [
    ("one-bit", 1, 0x80fa9c833698bbd5),
    ("one-bit", 2, 0x4d905b5e2e334f60),
    ("blob", 1, 0x3cc99c73744d3fa3),
    ("blob", 2, 0x557ca1ddecbbefb2),
    ("circuit", 1, 0x2d36230a61bbce97),
    ("circuit", 2, 0xa458d8b006bd2ee6),
    ("one-bit-tight", 1, 0x5774579947bc1e33),
    ("one-bit-tight", 2, 0x50d1ffda1dcfdef2),
];

#[test]
fn the_approved_presets_do_not_move() {
    let got: Vec<u64> = EXPECTED.iter().map(|&(n, s, _)| fingerprint(n, s)).collect();
    for (g, (n, s, _)) in got.iter().zip(EXPECTED) {
        println!("{n} seed {s}: {g:#018x}");
    }
    for (&got, (name, seed, want)) in got.iter().zip(EXPECTED) {
        assert_eq!(got, want, "{name} seed {seed}: the approved preset changed");
    }
}
