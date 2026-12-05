use orbit_view::uv_sphere;

#[test]
fn every_vertex_lies_on_the_sphere() {
    let (v, i) = uv_sphere(100.0, 8, 16);
    for p in &v {
        let d = (p.pos[0] * p.pos[0] + p.pos[1] * p.pos[1] + p.pos[2] * p.pos[2]).sqrt();
        assert!((d - 100.0).abs() < 1e-3, "distance {d}");
    }
    assert_eq!(v.len(), 9 * 17);
    assert_eq!(i.len(), 8 * 16 * 6);
    assert!(i.iter().all(|&k| (k as usize) < v.len()));
}
