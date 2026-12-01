//! Writes the entry board: one small self-contained HTML page for a phone, where each preset of the entry is
//! shown at three moments, on a light and a dark stand-in desktop, each time as a crop of the 4K screen at its
//! real grain, placed where the front passes at that moment. No picture is a mean of grains: the whole screen is
//! judged in the full-screen preview. Like the preview it computes the entry in the page (a WebGL2 shader) from
//! the part of each seed's coarse map the crop reads, and holds no copy of the core's logic. All its text is
//! French, kept in `TEXT_FR`.

mod shared;

use mere_log::{Level, observe};
use screensaver::params::ENTRY_SETTINGS;
use screensaver::variants::{ENTRY_VARIANTS, Variant};
use screensaver::{Entry, Params, Place, Side, Spread};
use shared::{ENTRY_JS, FONT, base64, blue_js, js_str, map_part, spread_js_with, Pools};
use std::time::Instant;

/// French text by English key. The page shows nothing that is not here, apart from numbers.
const TEXT_FR: &[(&str, &str)] = &[
    ("title", "Écran de veille : planche de l'entrée"),
    (
        "intro",
        "Chaque préréglage de l'entrée à trois moments, sur un faux bureau clair puis sombre. Chaque image est un morceau de l'écran 4K à son grain réel, un pixel du canevas pour un pixel de l'appareil, pris là où passe le front à ce moment. Aucune image n'est une moyenne de grains. L'écran entier se juge dans l'aperçu plein écran. Le bouton change la graine.",
    ),
    ("seed", "graine"),
    ("next_seed", "graine suivante"),
    ("light", "bureau clair"),
    ("dark", "bureau sombre"),
    ("moment", "de l'entrée"),
    ("inexact", "Le rapport de pixels de cet appareil n'est pas un nombre entier : les images sont proches du grain réel, pas exactes."),
    ("no_webgl", "Ce navigateur ne donne pas WebGL2 : rien ne peut être montré."),
    ("settings", "réglages :"),
    ("from", "départ"),
    ("then", "puis"),
    ("Top", "côté haut"),
    ("Bottom", "côté bas"),
    ("Left", "côté gauche"),
    ("Right", "côté droit"),
    ("corner", "coin"),
    ("inside", "dans l'écran"),
    ("organic_style", "étalement organique"),
    ("circuit_style", "étalement en circuit"),
    ("pressure_style", "étalement par proximité"),
    (
        "spaced",
        "Même réglage avec le motif espacé (Grain pattern 1) : les grains sont des points espacés comme semés à la main, et chacun passe au noir d'un coup.",
    ),
    (
        "one-bit",
        "Le one-bit du deuxième tour, tel qu'approuvé, depuis un seul endroit : chaque grain est le bureau ou noir, le noir grandit en une seule forme dont le bord ondule et s'émiette, et chaque grain passe au noir en 3 s, vite d'abord, puis plus lentement.",
    ),
    (
        "blob",
        "Un seul blob depuis un seul endroit, le noir est noir : une fine bande de grain au bord, une ligne nette derrière, puis du noir plein qui ne fait que grandir ; lent à quitter son départ, puis plus rapide à travers l'écran.",
    ),
    (
        "circuit",
        "L'étalement en circuit, en un bit : depuis un seul endroit, le noir mange l'écran par carrés de 8 px le long de lignes horizontales et verticales, file le long de quelques voies rapides qui se ramifient et se rejoignent, et trace ses diagonales en escaliers ; chaque grain passe au noir d'un coup.",
    ),
    (
        "pressure",
        "Le noir s'étale par proximité depuis un seul endroit : chaque grain passe au noir quand il y a assez de noir autour de lui, si bien que des points apparaissent seuls devant le bord, se serrent près de lui, et que tout est noir derrière.",
    ),
    (
        "circuit-solid",
        "Le circuit avec ses voies, ses croix et ses escaliers, mais le noir en un seul plan : un coin de bureau qu'il enferme est mangé par son bord aussitôt, quatre fois plus vite que le front.",
    ),
    (
        "one-bit-tight",
        "Le one-bit que le mainteneur a réglé dans la visionneuse : le noir quitte lentement son seul endroit, puis traverse l'écran en un peu plus d'une seconde ; une bande de grain étroite, un peu irrégulière, court à son bord, et derrière elle le noir est plein.",
    ),
];

/// The rows of the board: every entry variant, then the approved looks again with the spaced pattern (`entry_pattern`
/// 1), so that the pattern is seen on a look that exists without a preset of its own. A row is a variant, the
/// settings put over it, and whether the pattern is its extra.
fn rows() -> Vec<(&'static Variant, &'static [(&'static str, f32)])> {
    let spaced: &'static [(&'static str, f32)] = &[("entry_pattern", 1.0)];
    let mut rows: Vec<(&'static Variant, &'static [(&'static str, f32)])> = ENTRY_VARIANTS.iter().map(|v| (v, &[][..])).collect();
    for name in ["one-bit", "blob", "circuit-solid"] {
        rows.push((ENTRY_VARIANTS.iter().find(|v| v.name == name).expect("a variant of the board"), spaced));
    }
    rows
}

/// A row's parameters: the variant's, then the row's own settings.
fn row_params(v: &Variant, extra: &[(&str, f32)]) -> Params {
    let mut p = v.params();
    for &(n, x) in extra {
        p.set(n, x).expect("a setting of the entry");
    }
    p
}

/// A row's name as the board shows it: the variant's, then what is put over it.
fn row_name(v: &Variant, extra: &[(&str, f32)]) -> String {
    extra.iter().fold(v.name.to_string(), |name, (n, x)| format!("{name}, {n} {x}"))
}

/// A page this big or bigger is refused: the conversation that shows it has a limit.
const MAX_BYTES: usize = 450 * 1024;
const SCREEN: (u32, u32) = (3840, 2160);
/// The largest crop a page draws, in device pixels: a phone 360 px wide at a ratio of 3 is 1080 across, and a
/// crop is at most 160 px high. Each crop carries the part of the coarse map under this much screen.
const CROP: (u32, u32) = (1200, 432);
/// The moments shown, as shares of the entry's time.
const MOMENTS: [f64; 3] = [0.3, 0.5, 0.7];
const USAGE: &str = "usage: entry-board [--out PATH] [--seed N]\n  --seed N is the first of two seeds, N and N+1 (default 1)";

struct Args {
    out: String,
    seed: u64,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args { out: "target/screensaver/entry-board.html".into(), seed: 1 };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--out" => a.out = value()?,
            "--seed" => a.seed = value()?.parse().map_err(|_| "bad --seed".to_string())?,
            _ => return Err(String::new()),
        }
    }
    Ok(a)
}

fn fr(key: &str) -> Result<&'static str, String> {
    TEXT_FR.iter().find(|(k, _)| *k == key).map(|(_, t)| *t).ok_or_else(|| format!("no French text for `{key}`"))
}

fn html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A number the French way: a decimal comma, no trailing zeros.
fn num(x: f32) -> String {
    let s = format!("{:.2}", x);
    s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

/// Where a seed's entry starts, in French.
fn drawn_fr(s: &Spread, starts: u32) -> Result<String, String> {
    let mut words = Vec::new();
    for st in s.starts.iter().take(starts as usize) {
        words.push(match st.place {
            Place::Side { side, .. } => fr(match side {
                Side::Top => "Top",
                Side::Bottom => "Bottom",
                Side::Left => "Left",
                Side::Right => "Right",
            })?
            .to_string(),
            Place::Corner { right, bottom } => {
                format!("{} {} {}", fr("corner")?, if bottom { "bas" } else { "haut" }, if right { "droit" } else { "gauche" })
            }
            Place::Inside { x, y } => format!("{} ({} %, {} %)", fr("inside")?, (x * 100.0).round(), (y * 100.0).round()),
        });
    }
    let style = fr(match s.style {
        screensaver::Style::Organic => "organic_style",
        screensaver::Style::Circuit => "circuit_style",
        screensaver::Style::Pressure => "pressure_style",
    })?;
    Ok(format!("{style}, {} {}", fr("from")?, words.join(&format!(", {} ", fr("then")?))))
}

/// The line of settings a preset plays at, from its parameters: each setting's label, then its value, a curve as
/// its four numbers x1 y1 x2 y2.
fn settings_line(p: &Params) -> String {
    let all = p.entries();
    let get = |n: &str| all.iter().find(|(k, _)| *k == n).map(|(_, v)| *v).unwrap_or(0.0);
    ENTRY_SETTINGS
        .iter()
        .map(|s| format!("{} {}", s.label, s.fields().iter().map(|f| num(get(f))).collect::<Vec<_>>().join(" ")))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Where the front passes at `t`, in device pixels, whatever the length of the ramp behind it: the middle of
/// the tenth of the screen where most grains were reached in the 0.3 s before. The middle of the screen if none is.
fn front_at(e: &Entry, t: f64) -> (u32, u32) {
    // Counted on a grid of 10 x 10 boxes; the centre of the box with the most.
    let (bw, bh) = (SCREEN.0 / 10, SCREEN.1 / 10);
    let mut count = [0u32; 100];
    for (i, &a) in e.arrivals().iter().enumerate() {
        if (0.0..0.3).contains(&(t - a as f64)) {
            let (x, y) = ((i as u32 % e.cols) * e.grain, (i as u32 / e.cols) * e.grain);
            count[((y / bh).min(9) * 10 + (x / bw).min(9)) as usize] += 1;
        }
    }
    let best = (0..100).max_by_key(|&k| (count[k], std::cmp::Reverse(k))).unwrap_or(0) as u32;
    if count[best as usize] == 0 {
        return (SCREEN.0 / 2, SCREEN.1 / 2);
    }
    ((best % 10) * bw + bw / 2, (best / 10) * bh + bh / 2)
}

fn run(a: &Args) -> Result<(), String> {
    for v in &ENTRY_VARIANTS {
        fr(v.name)?;
    }
    let seeds = [a.seed, a.seed + 1];
    let rows = rows();
    // The coarse maps' base64 and the spreads' own fields, held once for every crop that reads the same.
    let mut pools = Pools::default();
    // Per seed, per preset, per moment: the time, the crop's corner and the part of the coarse map it reads.
    let mut seed_js = Vec::new();
    let mut drawn = Vec::new();
    for &seed in &seeds {
        let mut presets = Vec::new();
        let mut words = Vec::new();
        let mut places = std::collections::HashMap::new();
        for &(v, extra) in &rows {
            let p = row_params(v, extra);
            let e = Entry::new(seed, &p, SCREEN.0, SCREEN.1);
            // The circuit with its pockets filled: the crops carry the filled map, solved by the core.
            let filled = (!e.pace.fill_map.is_empty()).then_some(&e.pace.fill_map[..]);
            words.push(format!("\"{}\"", html(&drawn_fr(&e.spread, e.pace.starts)?)));
            let mut moments = Vec::new();
            for (m, share) in MOMENTS.into_iter().enumerate() {
                let t = share * e.end();
                // A row with settings put over a variant's is cropped where that variant's own row is, so that the
                // two compare at one place, and the page holds their map once.
                let (x, y) = *places.entry((v.name, m)).or_insert_with(|| {
                    let (fx, fy) = front_at(&e, t);
                    (fx.saturating_sub(CROP.0 / 2).min(SCREEN.0 - CROP.0), fy.saturating_sub(CROP.1 / 2).min(SCREEN.1 - CROP.1))
                });
                let part = map_part(&e.spread, x, y, CROP.0, CROP.1);
                moments.push(format!("{{t:{t},x:{x},y:{y},S:{}}}", spread_js_with(&e.spread, Some(part), filled, Some(&mut pools))));
            }
            presets.push(format!("[{}]", moments.join(",")));
        }
        seed_js.push(format!("[{}]", presets.join(",")));
        drawn.push(format!("[{}]", words.join(",")));
    }

    // The views are made by the page from these words, not written out for each row.
    let words = format!("[{},{}]", js_str(fr("light")?), js_str(fr("dark")?));
    let (moment, shares) = (js_str(fr("moment")?), format!("[{}]", MOMENTS.map(|m| m.to_string()).join(",")));
    let (inexact, no_webgl, settings_label) = (html(fr("inexact")?), html(fr("no_webgl")?), html(fr("settings")?));
    let mut boxes = String::new();
    let mut presets = Vec::new();
    let defaults = Params::default().entries();
    let base: Vec<String> = defaults.iter().map(|(n, x)| format!("{n}:{x}")).collect();
    for (i, &(v, extra)) in rows.iter().enumerate() {
        let params = row_params(v, extra);
        // Every parameter, by name (the page's shader reads the lumps' size and the like besides the settings), but
        // only where it departs from the defaults, which the page holds once as `BASE`.
        let sets: Vec<String> = params
            .entries()
            .iter()
            .filter(|(n, x)| defaults.iter().find(|(k, _)| k == n).map(|(_, d)| d) != Some(x))
            .map(|(n, x)| format!("{n}:{x}"))
            .collect();
        presets.push(format!("{{{}}}", sets.join(",")));
        boxes.push_str(&format!(
            "<section class=\"box\" data-p=\"{i}\"><div class=\"t\"><div class=\"name\">{name}</div><p>{q}</p><p class=\"small\">{settings_label} {line}</p><p class=\"small drawn\"></p></div>\n<p class=\"nogl\" hidden>{no_webgl}</p>\n<div class=\"views\"></div></section>\n",
            name = html(&row_name(v, extra)),
            q = html(&if extra.is_empty() { fr(v.name)?.to_string() } else { format!("{} {}", fr(v.name)?, fr("spaced")?) }),
            line = html(&settings_line(&params)),
        ));
    }

    let cmd = format!("cargo run -p screensaver --release --bin entry-board -- --seed {}", a.seed);
    let page = TEMPLATE
        .replace("__FONT__", &base64(FONT))
        .replace("__TITLE__", &html(fr("title")?))
        .replace("__INTRO__", &html(fr("intro")?))
        .replace("__NEXT__", &html(fr("next_seed")?))
        .replace("__SEEDWORD__", &html(fr("seed")?))
        .replace("__INEXACT__", &inexact)
        .replace("__BOXES__", &boxes)
        .replace("__CMD__", &html(&cmd))
        .replace("__WORDS__", &words)
        .replace("__MOMENTWORD__", &moment)
        .replace("__SHARES__", &shares)
        .replace("__BASE__", &format!("{{{}}}", base.join(",")))
        .replace("__PRESETS__", &format!("[{}]", presets.join(",")))
        .replace("__SEEDLIST__", &format!("[{}]", seeds.map(|s| s.to_string()).join(",")))
        .replace("__CROPS__", &format!("[{}]", seed_js.join(",")))
        .replace("__DRAWN__", &format!("[{}]", drawn.join(",")))
        .replace("__WIDTH__", &SCREEN.0.to_string())
        .replace("__HEIGHT__", &SCREEN.1.to_string())
        .replace("__CROPW__", &CROP.0.to_string())
        .replace("__CROPH__", &CROP.1.to_string())
        .replace("__MAPS__", &format!("[{}]", pools.maps.iter().map(|m| format!("\"{m}\"")).collect::<Vec<_>>().join(",")))
        .replace("__HEADS__", &format!("[{}]", pools.heads.join(",")))
        .replace("__BLUE__", &blue_js())
        .replace("__ENTRY__", ENTRY_JS);
    observe!(Info, "seeds {}, {}, page of {} bytes (limit {MAX_BYTES}), {} maps of {} bytes, {} spreads", seeds[0], seeds[1], page.len(), pools.maps.len(), pools.maps.iter().map(|m| m.len()).sum::<usize>(), pools.heads.len());
    if page.len() >= MAX_BYTES {
        return Err(format!("the page is {} bytes, the limit is {MAX_BYTES}: nothing written", page.len()));
    }
    let path = std::path::Path::new(&a.out);
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create the folder of the output: {e}"))?;
    }
    std::fs::write(path, &page).map_err(|e| format!("cannot write the output: {e}"))?;
    let full = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    observe!(Info, "wrote {} ({} bytes)", full.display(), page.len());
    Ok(())
}

fn main() {
    mere_log::add_sink(mere_log::stderr_sink(Level::Info));
    let t0 = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = match parse(&args) {
        Ok(a) => a,
        Err(m) => {
            if !m.is_empty() {
                observe!(Error, "{m}");
            }
            eprintln!("{USAGE}");
            std::process::exit(if m.is_empty() { 2 } else { 1 });
        }
    };
    if let Err(m) = run(&a) {
        observe!(Error, "{m}");
        std::process::exit(1);
    }
    observe!(Info, "done in {:.2} s", t0.elapsed().as_secs_f64());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_variant_has_its_question() {
        for v in &ENTRY_VARIANTS {
            assert!(fr(v.name).is_ok(), "{}", v.name);
        }
        for k in ["title", "intro", "seed", "next_seed", "light", "dark", "moment", "inexact", "no_webgl", "settings", "from", "then", "corner", "inside", "organic_style", "circuit_style", "pressure_style", "spaced"] {
            assert!(fr(k).is_ok(), "{k}");
        }
    }

    #[test]
    fn arguments_parse() {
        let a = parse(&["--seed".into(), "7".into()]).unwrap();
        assert_eq!(a.seed, 7);
        assert!(parse(&["--nope".into()]).is_err());
        assert!(parse(&["--seed".into()]).is_err());
    }

    #[test]
    fn the_settings_line_shows_every_setting() {
        assert_eq!(
            settings_line(&ENTRY_VARIANTS[0].params()),
            "Bits 1 · Grain 2 · Spread time 6,25 · Spread curve 0 0 1 1 · Starting places 1 · Start gap 0,3 · Wobble 0,5 · Roughness 1 · Darken time 3 · Darken curve 0,5 0,85 0,85 1 · Passage grey 0 · Style 0 · Grain pattern 0 · Hole filling 0"
        );
        // Every setting of the entry is in the line, a curve as its four numbers.
        let line = settings_line(&ENTRY_VARIANTS[2].params());
        for s in &ENTRY_SETTINGS {
            assert!(line.contains(s.label), "{}", s.label);
        }
        assert!(line.contains("Spread curve 0,25 0,05 0,65 0,5"), "{line}");
    }

    #[test]
    fn the_blob_asks_its_question_and_no_wave_is_left() {
        assert!(fr("blob").unwrap().starts_with("Un seul blob depuis un seul endroit, le noir est noir"));
        assert!(fr("wave").is_err());
        for name in ["one-bit", "circuit"] {
            assert!(fr(name).unwrap().contains("depuis un seul endroit"), "{name}");
        }
    }

    #[test]
    fn the_board_fits_and_averages_nothing() {
        let out = std::env::temp_dir().join(format!("entry-board-{}.html", std::process::id()));
        run(&Args { out: out.display().to_string(), seed: 1 }).unwrap();
        let page = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        assert!(page.len() < MAX_BYTES, "{} bytes", page.len());
        // The four rules of the frame that shows the page. First, it is 360 px wide: nothing is wider than that, in
        // the style or in a canvas, which takes its size from its box.
        let style = page[..page.find("<script>").unwrap()].replace(&base64(FONT), "");
        assert!(!style.contains("min-width"), "a minimum width");
        for (i, _) in style.match_indices("width:") {
            if style[..i].ends_with("max-") || style[..i].ends_with("border-") || style[..i].ends_with("outline-") {
                continue;
            }
            let digits: String = style[i + 6..].trim_start().chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() && style[i + 6..].trim_start()[digits.len()..].starts_with("px") {
                assert!(digits.parse::<u32>().unwrap() <= 360, "a width of {digits} px");
            }
        }
        assert!(style.contains("width: 100%"), "the boxes take the width of the frame");
        assert!(TEMPLATE.contains("clientWidth") && TEMPLATE.contains("Math.min(CROPW"), "a canvas is never wider than its box");
        // Second, no height of the viewport anywhere, the page, the shader and the texts included.
        assert!(!TEMPLATE.contains("vh") && !ENTRY_JS.contains("vh") && TEXT_FR.iter().all(|(_, t)| !t.contains("vh")), "a height of the viewport");
        // Third, no full height on html or body, nor on any rule: the frame sizes the page.
        assert!(!style.contains("height:100%") && !style.contains("height: 100%"));
        for rule in style.split('}') {
            let selector = rule.split('{').next().unwrap_or("");
            if selector.split(',').any(|s| matches!(s.trim(), "html" | "body")) {
                assert!(!rule.contains("height"), "a height on html or body: {rule}");
            }
        }
        // Fourth, under 450 KB (above), and no view averages grains.
        assert!(!ENTRY_JS.contains("avg") && !TEMPLATE.contains("avg"), "a view that averages grains");
    }
}

// The frame that shows the page paints its own background, so neither html nor body sets a colour or a height:
// every box carries its black itself, and the page is as tall as its content.
const TEMPLATE: &str = r##"<!doctype html>
<html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>__TITLE__</title>
<!-- IBM Plex Mono, copyright IBM Corp., SIL Open Font License 1.1 -->
<style>
@font-face { font-family: "Plex"; src: url(data:font/woff2;base64,__FONT__) format("woff2"); font-weight: 400; }
* { box-sizing: border-box; }
body { margin: 0; font: 14px/1.45 "Plex", monospace; }
main { width: 100%; max-width: 728px; margin: 0 auto; }
.box { width: 100%; margin: 0 0 8px; background: #000; color: #d0d0d0; padding-bottom: 8px; }
.t { padding: 10px 12px; }
h1 { margin: 0 0 6px; font-size: 16px; font-weight: 400; color: #fff; }
p { margin: 0 0 4px; }
.name { margin-bottom: 4px; font-size: 13px; color: #fff; overflow-wrap: anywhere; }
.small { font-size: 11px; color: #888; overflow-wrap: anywhere; }
button { font: 12px "Plex", monospace; color: #d0d0d0; background: #181818; border: 1px solid #555; padding: 4px 8px; margin: 6px 8px 6px 0; cursor: pointer; }
.nogl, .inexact { padding: 0 12px; color: #c8a050; }
.views { padding: 0 12px; }
.cell { position: relative; width: 100%; height: 140px; overflow: hidden; background: #000; }
.cell canvas { display: block; }
.cap { margin: 2px 0 8px; }
</style></head><body>
<main>
<section class="box"><div class="t"><h1>__TITLE__</h1><p>__INTRO__</p><button id="next">__NEXT__</button><p class="small" id="seed"></p><p class="inexact small" hidden>__INEXACT__</p></div></section>
__BOXES__<section class="box"><div class="t small">__CMD__</div></section>
</main>
<script>
"use strict";
const b64=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
__ENTRY__
__BLUE__
const M=__MAPS__, H=__HEADS__;
const BASE=__BASE__, PRESETS=__PRESETS__.map(d=>Object.assign({},BASE,d)), SEEDS=__SEEDLIST__, CROPS=__CROPS__, DRAWN=__DRAWN__;
const WIDTH=__WIDTH__, HEIGHT=__HEIGHT__, CROPW=__CROPW__, CROPH=__CROPH__;
for(const s of CROPS)for(const p of s)for(const m of p)decodeSpread(m.S);
// The stand-in desktop of the saver (demos/saver, stand_in), drawn in display pixels from (ox, oy).
function desk(ctx,dark,ox,oy,W,H){
  const stops=dark?["#232a37","#1c1e24","#2a2520"]:["#6f86a3","#9aa3ad","#c9b896"];
  const [win,border,band]=dark?["#202020","#3a3a3a","#2b2b2b"]:["#e9e9ea","#8a8f96","#d3d6da"];
  // t = (x / WIDTH + y / HEIGHT) / 2 along the gradient's line.
  const vx=1/(2*WIDTH), vy=1/(2*HEIGHT), n=vx*vx+vy*vy;
  const g=ctx.createLinearGradient(-ox,-oy,-ox+vx/n,-oy+vy/n);
  g.addColorStop(0,stops[0]); g.addColorStop(0.45,stops[1]); g.addColorStop(1,stops[2]);
  ctx.fillStyle=g; ctx.fillRect(0,0,W,H);
  for(const [sx,sy,sw,sh] of [[0.08,0.10,0.42,0.50],[0.55,0.18,0.35,0.40],[0.20,0.62,0.50,0.30]]){
    const x0=Math.round(sx*WIDTH), y0=Math.round(sy*HEIGHT), x1=Math.round((sx+sw)*WIDTH), y1=Math.round((sy+sh)*HEIGHT);
    const bandEnd=y0+Math.round((y1-y0)*0.08);
    ctx.fillStyle=border; ctx.fillRect(x0-ox,y0-oy,x1-x0,y1-y0);
    ctx.fillStyle=win; ctx.fillRect(x0+1-ox,y0+1-oy,x1-x0-2,y1-y0-2);
    ctx.fillStyle=band; ctx.fillRect(x0+1-ox,y0+1-oy,x1-x0-2,bandEnd-y0-1);
  }
}
let cur=0;
const seedEl=document.getElementById("seed");
const gl=document.createElement("canvas");
let R=null;
try{ R=EntryGL(gl); }catch(e){ R=null; }
// Each box's six views: a light then a dark stand-in desktop, at each moment.
const WORDS=__WORDS__, MOMENTWORD=__MOMENTWORD__, SHARES=__SHARES__;
for(const box of document.querySelectorAll("section[data-p]")){
  ["light","dark"].forEach((desk,d)=>SHARES.forEach((share,m)=>{
    const cell=document.createElement("div"), cv=document.createElement("canvas"), cap=document.createElement("div"), at=document.createElement("span");
    cell.className="cell"; cv.dataset.p=box.dataset.p; cv.dataset.m=m; cv.dataset.d=desk; cell.appendChild(cv);
    cap.className="cap small"; at.className="at"; cap.append(WORDS[d]+", "+Math.round(share*100)+" % "+MOMENTWORD,at);
    box.querySelector(".views").append(cell,cap);
  }));
}
const views=Array.from(document.querySelectorAll("canvas[data-p]")).map(cv=>({cv,p:+cv.dataset.p,m:+cv.dataset.m,dark:cv.dataset.d==="dark"}));
function draw(){
  seedEl.textContent="__SEEDWORD__ "+SEEDS[cur];
  document.querySelectorAll("section[data-p]").forEach(s=>{ s.querySelector(".drawn").textContent=DRAWN[cur][+s.dataset.p]; });
  if(!R)return;
  const dpr=window.devicePixelRatio||1;
  document.querySelector(".inexact").hidden=dpr%1===0;
  for(const v of views){
    // One canvas pixel for one device pixel: the canvas is as many device pixels as its box, never more than the crop.
    const box=v.cv.parentElement, W=Math.min(CROPW,Math.round(box.clientWidth*dpr)), H=Math.min(CROPH,Math.round(box.clientHeight*dpr));
    if(!W||!H)continue;
    v.cv.width=W; v.cv.height=H; v.cv.style.width=W/dpr+"px"; v.cv.style.height=H/dpr+"px";
    const c=CROPS[cur][v.p][v.m], ox=c.x+Math.floor((CROPW-W)/2), oy=c.y+Math.floor((CROPH-H)/2);
    gl.width=W; gl.height=H;
    R.setSpread(c.S);
    R.draw(c.t,PRESETS[v.p],{origin:[ox,oy],width:WIDTH,height:HEIGHT,scale:1,raw:false});
    const ctx=v.cv.getContext("2d");
    desk(ctx,v.dark,ox,oy,W,H);
    ctx.drawImage(gl,0,0);
    v.cv.parentElement.nextElementSibling.querySelector(".at").textContent=" ("+c.t.toFixed(1).replace(".",",")+" s)";
  }
}
if(!R){ for(const s of document.querySelectorAll("section[data-p]")){ s.querySelector(".nogl").hidden=false; s.querySelector(".views").hidden=true; } }
document.getElementById("next").addEventListener("click",()=>{ cur=(cur+1)%SEEDS.length; draw(); });
let pending=0;
window.addEventListener("resize",()=>{ clearTimeout(pending); pending=setTimeout(draw,100); });
draw();
</script>
</body></html>
"##;
