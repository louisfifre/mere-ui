
use mere_math::Rect;
use mere_layout::{NodeId, Overflow, Position, Tree};
use shell_boxes::draw_boxes;
use shell_boxes::gallery::{GALLERY, build_gallery};

mod common;

fn near(a: Rect, x: f32, y: f32, w: f32, h: f32) {
    let ok = |p: f32, q: f32| (p - q).abs() < 0.01;
    assert!(ok(a.x, x) && ok(a.y, y) && ok(a.w, w) && ok(a.h, h), "got {a:?}, wanted ({x}, {y}, {w}, {h})");
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w - 0.01 && b.x < a.x + a.w - 0.01 && a.y < b.y + b.h - 0.01 && b.y < a.y + a.h - 0.01
}

fn check_siblings(t: &Tree, n: NodeId) {
    if t.style(n).overflow != Overflow::Visible {
        return;
    }
    let kids: Vec<NodeId> = t.children(n).iter().copied().filter(|&k| t.style(k).position != Position::Absolute).collect();
    for (i, &a) in kids.iter().enumerate() {
        for &b in &kids[i + 1..] {
            assert!(!overlap(t.abs_rect(a), t.abs_rect(b)), "{} overlaps {}", t.name(a), t.name(b));
        }
    }
    for &k in t.children(n) {
        check_siblings(t, k);
    }
}

#[test]
fn settings_rows_split_label_output_and_field() {
    let g = build_gallery();
    let t = &g.tree;
    let row = &g.settings[1];
    near(t.rect(row.label), 0.0, 5.0, 213.6, 18.0);
    near(t.rect(row.output), 223.6, 5.0, 28.8, 18.0);
    near(t.rect(row.field), 262.4, 2.0, 57.6, 24.0);
    near(t.rect(g.settings[2].hint.unwrap()), 0.0, 26.0, 320.0, 22.5);
}

#[test]
fn figures_align_on_the_baseline_and_the_rule_spans_all() {
    let g = build_gallery();
    let t = &g.tree;
    let [name, value, before] = g.figure_row;
    near(t.rect(name), 0.0, 0.0, 239.6, 21.0);
    near(t.rect(value), 253.6, 0.0, 33.6, 21.0);
    near(t.rect(before), 301.2, 2.25, 28.8, 18.0);
    near(t.rect(g.rule), 0.0, 79.0, 330.0, 1.0);
}

#[test]
fn ore_rows_and_their_head_use_their_own_character_width() {
    let g = build_gallery();
    let t = &g.tree;
    let row = &g.ore_rows[0];
    near(t.rect(row.swatch), 0.0, 7.0, 12.0, 12.0);
    near(t.rect(row.inputs[0]), 160.8, 2.0, 43.2, 22.0);
    near(t.rect(row.inputs[1]), 214.0, 2.0, 36.0, 22.0);
    near(t.rect(row.inputs[2]), 260.0, 2.0, 36.0, 22.0);
    near(t.rect(g.ore_tries), 170.4, t.rect(g.ore_tries).y, 39.6, 16.5);
}

#[test]
fn biome_cells_keep_their_minimum_widths() {
    let g = build_gallery();
    let row = &g.biome_rows[0];
    near(g.tree.rect(row.width), 221.2, g.tree.rect(row.width).y, 57.6, 18.0);
    near(g.tree.rect(row.share), 286.8, g.tree.rect(row.share).y, 43.2, 18.0);
}

#[test]
fn the_run_block_has_three_choices_and_a_generate_row() {
    let g = build_gallery();
    let t = &g.tree;
    for (i, x) in [0.0, 107.667, 215.333].into_iter().enumerate() {
        let r = t.rect(g.choices[i]);
        near(r, x, r.y, 104.667, r.h);
    }
    let gen_ = t.rect(g.generate);
    near(gen_, 0.0, gen_.y, 280.0, 34.0);
    near(t.rect(g.icon), 11.0, 11.0, 12.0, 12.0);
    near(t.rect(g.stop_run), 286.0, gen_.y, 34.0, 34.0);
}

#[test]
fn the_stage_stacks_its_frame_and_absolute_boxes() {
    let g = build_gallery();
    let t = &g.tree;
    near(t.rect(g.frame), 67.0, 0.0, 196.0, 196.0);
    near(t.rect(g.flat), 0.0, 0.0, 196.0, 196.0);
    near(t.rect(g.cut_line), -9.0, 98.0, 214.0, 0.0);
    near(t.rect(g.note_text), 44.0, 62.0, 108.0, 72.0);
    near(t.rect(g.under), 0.0, 206.0, 196.0, 49.0);
    assert!((t.content_size(g.frame).y - 255.0).abs() < 0.01);
}

#[test]
fn the_scroll_box_is_cut_at_90_and_knows_its_content() {
    let g = build_gallery();
    assert!((g.tree.rect(g.scroll).h - 90.0).abs() < 0.01);
    assert!((g.tree.content_size(g.scroll).y - 172.0).abs() < 0.01);
    assert_eq!(g.scroll_rows.len(), 8);
}

#[test]
fn everything_fits_the_sheet_and_nothing_overlaps() {
    let g = build_gallery();
    for &c in &g.cells {
        let r = g.tree.abs_rect(c);
        assert!(r.y + r.h <= GALLERY.1 - 20.0 + 0.01, "{} ends at {}", g.tree.name(c), r.y + r.h);
    }
    check_siblings(&g.tree, g.root);
}

#[test]
fn gallery_picture() {
    let g = build_gallery();
    println!("{}", g.tree.dump(g.root));
    let list = draw_boxes(&g.tree, g.root, GALLERY.0, GALLERY.1);
    common::write_picture(&list, GALLERY.0 as u32, GALLERY.1 as u32, "gallery.png");
}

#[test]
fn labels_stay_inside_their_box_and_the_picture() {
    let g = build_gallery();
    let labels = shell_boxes::label_rects(&g.tree, g.root, GALLERY.0, GALLERY.1);
    assert!(labels.len() > 20, "only {} labels", labels.len());
    for l in &labels {
        let b = g.tree.abs_rect(l.node);
        let inside = l.rect.x >= b.x - 0.01 && l.rect.y >= b.y - 0.01 && l.rect.x + l.rect.w <= b.x + b.w + 0.01 && l.rect.y + l.rect.h <= b.y + b.h + 0.01;
        assert!(inside, "label {:?} leaves its box {b:?}", l.text);
        assert!(l.rect.x >= 0.0 && l.rect.y >= 0.0 && l.rect.x + l.rect.w <= GALLERY.0 && l.rect.y + l.rect.h <= GALLERY.1, "label {:?} leaves the picture", l.text);
    }
    for (i, a) in labels.iter().enumerate() {
        for b in &labels[i + 1..] {
            assert!(!overlap(a.rect, b.rect), "labels {:?} and {:?} overlap", a.text, b.text);
        }
    }
    fn descendants(t: &mere_layout::Tree, n: mere_layout::NodeId, out: &mut Vec<mere_layout::NodeId>) {
        for &c in t.children(n) {
            out.push(c);
            descendants(t, c, out);
        }
    }
    for l in &labels {
        let mut ds = Vec::new();
        descendants(&g.tree, l.node, &mut ds);
        for d in ds {
            let r = g.tree.abs_rect(d);
            if r.w <= 0.0 && r.h <= 0.0 {
                continue;
            }
            let r = mere_math::Rect::new(r.x, r.y, r.w.max(0.01), r.h.max(0.01));
            assert!(!overlap(l.rect, r), "label {:?} sits on its descendant {}", l.text, g.tree.name(d));
        }
    }
    let leaves = |name: &str| labels.iter().any(|l| g.tree.name(l.node) == name || l.text.starts_with(name));
    for name in ["64 blocks", "1 min 30 s", "Coal", "Plains", "Forest", "1.40"] {
        assert!(leaves(name), "no label for the leaf {name}");
    }
}
