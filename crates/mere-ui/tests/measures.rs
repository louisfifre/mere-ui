//! The spacing rule held by a test: a measure is typed only in `tokens.rs`. Every other source file of the kit
//! names a token, or works one out from tokens. A widget that types a number of its own fails here with its file
//! and line, so that a change of the design system stays a change of one file.
//!
//! The check reads the sources as text. It refuses a bare non-zero number given to a layout measure (`Dim::Px`,
//! `Track::Px`, `Side::Px`, `Edges::all`, `Edges::vh`, `Edges::new`, a `gap: Vec2::new`) and a constant of type
//! `f32` or `Vec2` that is only numbers. Arithmetic on tokens, such as halving a difference, passes: its numbers
//! are not measures. Shapes drawn inside a paint (a glyph's pixels, a chevron's points) are not measures of the
//! layout and are left out.

use std::path::Path;

/// The constants that may keep a number outside `tokens.rs`, each with its reason.
const EXCEPTIONS: &[(&str, &str, &str)] = &[
    ("text.rs", "ADVANCE_EM", "a ratio of the font, in em, not a measure in px"),
    ("text.rs", "ASCENT_EM", "a ratio of the font, in em"),
    ("text.rs", "DESCENT_EM", "a ratio of the font, in em"),
    ("text.rs", "XHEIGHT_EM", "a ratio of the font, in em"),
    ("text.rs", "BODY_LINE", "the line height of the body text: it belongs to the type, kept with it in text.rs"),
    ("scroll.rs", "WHEEL_STEP", "how far a wheel notch moves the content: a behaviour, not a measure of the look"),
];

const LAYOUT_CALLS: &[&str] = &["Dim::Px(", "Track::Px(", "Side::Px(", "Edges::all(", "Edges::vh(", "Edges::new(", "gap: Vec2::new("];

/// A bare number literal other than zero, as written in the sources.
fn nonzero_literal(s: &str) -> bool {
    let s = s.trim().trim_start_matches('-').trim_end_matches("f32").trim_end_matches('_');
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '_') && s.chars().any(|c| c.is_ascii_digit() && c != '0')
}

/// The arguments of a call, `rest` starting just after its opening parenthesis, split at its own commas.
fn arguments(rest: &str) -> Vec<&str> {
    let (mut depth, mut start, mut args) = (0usize, 0usize, Vec::new());
    for (i, c) in rest.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => {
                args.push(&rest[start..i]);
                return args;
            }
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                args.push(&rest[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    args
}

/// The code of a line without its comment.
fn code(line: &str) -> &str {
    let t = line.trim_start();
    if t.starts_with("//") {
        return "";
    }
    match line.find(" //") {
        Some(i) => &line[..i],
        None => line,
    }
}

/// Every measure typed as a number in `source`, as "line: text".
fn typed_measures(file: &str, source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (n, line) in source.lines().enumerate() {
        let c = code(line);
        let mut bad = false;
        for call in LAYOUT_CALLS {
            let mut from = 0;
            while let Some(i) = c[from..].find(call) {
                let rest = &c[from + i + call.len()..];
                bad |= arguments(rest).iter().any(|a| nonzero_literal(a));
                from += i + call.len();
            }
        }
        if let Some(i) = c.find("const ") {
            let decl = &c[i + "const ".len()..];
            if let (Some(colon), Some(eq)) = (decl.find(':'), decl.find('=')) {
                let name = decl[..colon].trim();
                let ty = decl[colon + 1..eq].trim();
                let value = decl[eq + 1..].trim().trim_end_matches(';');
                let only_numbers = match ty {
                    "f32" => nonzero_literal(value),
                    "Vec2" => value.strip_prefix("Vec2::new(").is_some_and(|r| {
                        let a = arguments(r);
                        a.iter().all(|x| nonzero_literal(x) || x.trim() == "0.0") && a.iter().any(|x| nonzero_literal(x))
                    }),
                    _ => false,
                };
                let excused = EXCEPTIONS.iter().any(|&(f, k, _)| f == file && k == name);
                bad |= only_numbers && !excused;
            }
        }
        if bad {
            found.push(format!("{}: {}", n + 1, line.trim()));
        }
    }
    found
}

#[test]
fn no_widget_types_a_measure_of_its_own() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = 0;
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&src).expect("the kit's sources") {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.ends_with(".rs") || name == "tokens.rs" {
            continue;
        }
        files += 1;
        let source = std::fs::read_to_string(&path).unwrap();
        found.extend(typed_measures(&name, &source).into_iter().map(|l| format!("{name}:{l}")));
    }
    assert!(files > 10, "the sources were not read: {files} files");
    assert!(found.is_empty(), "measures typed outside tokens.rs (name a token there):\n{}", found.join("\n"));
}

#[test]
fn the_check_refuses_what_it_should() {
    let refused = [
        "Style { w: Dim::Px(12.0), ..Style::default() }",
        "pad: Edges::vh(3.0, 0.0),",
        "pad: Edges::new(0.0, 0.0, 0.0, 1.0),",
        "gap: Vec2::new(8.0, 0.0),",
        "cols: Tracks::new(&[Track::Px(72.0), Track::Auto]),",
        "margin: Margin { left: Side::Px(-4.0), ..Margin::default() },",
        "pub const GUTTER: f32 = 12.0;",
        "        const SQUARE: f32 = 8.0;",
        "pub(crate) const CHEVRON: Vec2 = Vec2::new(8.0, 5.0);",
    ];
    for line in refused {
        assert_eq!(typed_measures("widgets.rs", line).len(), 1, "should be refused: {line}");
    }
    let passed = [
        "Style { w: Dim::Px(GAP), min_w: Dim::Px(0.0), ..Style::default() }",
        "pad: Edges::vh((CONTROL_COMPACT - BODY_LINE) / 2.0, 0.0),",
        "pad: Edges::new(0.0, 0.0, 0.0, FRAME),",
        "cols: Tracks::new(&[Track::MinMaxFr0(1.0), Track::Px(SWATCH_W)]),",
        "pub const GUTTER: f32 = SPACE_12;",
        "const THUMB_X: f32 = ((GUTTER - THUMB_W) / 2.0).ceil();",
        "// Style { w: Dim::Px(12.0) } in a comment",
        "const NUDGE: f64 = 0.01;",
    ];
    for line in passed {
        assert!(typed_measures("widgets.rs", line).is_empty(), "should pass: {line}");
    }
    assert!(typed_measures("text.rs", "pub const BODY_LINE: f32 = 18.0;").is_empty(), "a listed exception");
}
