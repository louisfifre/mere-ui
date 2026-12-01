//! Writes the entry board: one small self-contained HTML page for a phone, where each variant of the entry
//! plays in a loop on three seeds, reduced, and on a strip at the screen's real grain. Like the preview it replays
//! data the core computed and holds no copy of its logic. All its text is French, kept in `TEXT_FR`.

mod shared;

use mere_log::{Level, observe};
use screensaver::variants::ENTRY_VARIANTS;
use screensaver::{Entry, Params};
use shared::{FONT, SHADE_JS, UNPACK_JS, base64, drawn_text, entry_frames, look_js, pack_rows, place_bytes};
use std::time::Instant;

/// French text by English key: `title`, `intro`, `seed`, `strip` (with `{seed}`), and one key per entry
/// variant name for its question. The page shows nothing that is not here.
const TEXT_FR: &[(&str, &str)] = &[
    ("title", "Écran de veille : planche de l'entrée"),
    ("intro", "Chaque variante d'entrée joue en boucle avec trois graines, sur un faux bureau clair, et dessous les mêmes trois sur un faux bureau sombre : l'écran entier, réduit. La bande du dessous en montre un morceau au grain réel de l'écran, avec la première graine, sur les deux bureaux. Une graine change le côté, le nombre de départs, la durée et l'inégalité de l'étalement."),
    ("seed", "graine"),
    ("light", "clair"),
    ("dark", "sombre"),
    ("strip", "Au grain réel de l'écran (2 pixels), graine {seed}, sur le bureau clair puis sur le sombre."),
    ("dithered", "La descente en quatre gris répartis par une trame ordonnée : une fine texture de grains se lit-elle mieux qu'un gris lisse ?"),
    ("veil-ahead", "Un voile noir court 1,5 s devant le front, jusqu'à moitié sombre : le bureau semble-t-il s'assombrir avant de partir ?"),
    ("black-fade", "La trame de dithered, mais en noir dont l'opacité monte depuis le bureau lui-même, en quatre niveaux, vite puis lentement sur 2 à 3 s : est-ce le même style, sans le saut vers le gris au front ?"),
    ("one-bit", "Chaque grain est soit le bureau, soit noir ; seule la part de grains noirs grandit, sur 2,5 à 3,5 s : l'aspect pixel porte-t-il le style ?"),
    ("long-veil", "Le voile comme début de la même descente : il part 3,5 s avant le front, atteint 60 % au front, et le front ne fait que le finir : un seul mouvement qui couvre la plus grande part de l'écran ?"),
    ("grey-passage", "La descente de black-fade, qui passe par un gris bas, jusqu'à 48 à mi-opacité : ajoute-t-il de la matière sur un bureau clair, et voit-on qu'il éclaircit un bureau sombre ?"),
];

/// A page this big or bigger is refused: the conversation that shows it has a limit.
const MAX_BYTES: usize = 450 * 1024;
const FPS: u32 = 30;
/// The thumbnails' screen, and the grain they are computed at (4: 960 x 540 grains, quick to prepare).
const SCREEN: (u32, u32) = (3840, 2160);
const THUMB_GRAIN: u32 = 4;
/// A thumbnail's map: one grain in each block of `THUMB_GRAIN` squared, the middle one.
const THUMB: (usize, usize) = (240, 135);
/// The strip: the widest frame (728 CSS px) and its height cut to 240 device pixels (360 made the page too big), at the real grain 2.
const STRIP_SCREEN: (u32, u32) = (1456, 240);
const STRIP_COLS: usize = 728;
const USAGE: &str = "usage: entry-board [--out PATH] [--seed N]\n  --seed N is the first of three seeds, N, N+1 and N+2 (default 1)";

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

/// The thumbnail's map out of a grain-4 entry: its frames and place bytes, one grain per block.
fn thumb(e: &Entry) -> (Vec<u8>, Vec<u8>) {
    let (frames, places) = (entry_frames(e, FPS), place_bytes(e));
    let step = THUMB_GRAIN as usize;
    let cols = e.cols as usize;
    let pick = |all: &[u8]| -> Vec<u8> {
        (0..THUMB.1).flat_map(|y| (0..THUMB.0).map(move |x| (y * step + step / 2) * cols + x * step + step / 2)).map(|i| all[i]).collect()
    };
    (pick(&frames), pick(&places))
}

fn run(a: &Args) -> Result<(), String> {
    for v in &ENTRY_VARIANTS {
        fr(v.name)?;
    }
    let (title, intro, seed_word) = (fr("title")?, fr("intro")?, fr("seed")?);
    let (light_word, dark_word) = (fr("light")?, fr("dark")?);
    let seeds = [a.seed, a.seed + 1, a.seed + 2];

    let mut base = Params::default();
    base.entry_grain_px = THUMB_GRAIN;
    let mut maps = Vec::new();
    for &s in &seeds {
        let e = Entry::new(s, &base, SCREEN.0, SCREEN.1);
        assert_eq!((e.cols as usize, e.rows as usize), (THUMB.0 * THUMB_GRAIN as usize, THUMB.1 * THUMB_GRAIN as usize));
        let (frames, places) = thumb(&e);
        maps.push(format!(
            "{{cols:{},rows:{},arr:\"{}\",place:\"{}\"}}",
            THUMB.0,
            THUMB.1,
            base64(&pack_rows(&frames, THUMB.0)),
            base64(&pack_rows(&places, THUMB.0))
        ));
    }
    let strip = Entry::new(seeds[0], &Params::default(), STRIP_SCREEN.0, STRIP_SCREEN.1);
    assert_eq!(strip.cols as usize, STRIP_COLS);
    maps.push(format!(
        "{{cols:{},rows:{},arr:\"{}\",place:\"{}\"}}",
        strip.cols,
        strip.rows,
        base64(&pack_rows(&entry_frames(&strip, FPS), STRIP_COLS)),
        base64(&pack_rows(&place_bytes(&strip), STRIP_COLS))
    ));

    let (mut boxes, mut vars) = (String::new(), Vec::new());
    for (i, v) in ENTRY_VARIANTS.iter().enumerate() {
        let mut thumb_params = v.params();
        thumb_params.entry_grain_px = THUMB_GRAIN;
        let mut looks = Vec::new();
        let (mut cells, mut cells_dark) = (String::new(), String::new());
        for (m, &s) in seeds.iter().enumerate() {
            let e = Entry::new(s, &thumb_params, SCREEN.0, SCREEN.1);
            looks.push(look_js(&e, FPS));
            for (d, word, out) in [(0, light_word, &mut cells), (1, dark_word, &mut cells_dark)] {
                out.push_str(&format!(
                    "<div><canvas class=\"th\" data-v=\"{i}\" data-m=\"{m}\" data-d=\"{d}\" title=\"{}\"></canvas><div class=\"small\">{} {s} · {}</div></div>",
                    html(&drawn_text(&e)),
                    html(seed_word),
                    html(word)
                ));
            }
        }
        looks.push(look_js(&Entry::new(seeds[0], &v.params(), STRIP_SCREEN.0, STRIP_SCREEN.1), FPS));
        observe!(Info, "{}: looks of {} bytes", v.name, looks.iter().map(|l| l.len()).sum::<usize>());
        boxes.push_str(&format!(
            "<section class=\"box\"><div class=\"t\"><div class=\"name\">{}</div><p>{}</p></div>\n<div class=\"grid\">{cells}</div>\n<div class=\"grid g2\">{cells_dark}</div>\n<canvas class=\"st\" data-v=\"{i}\" data-m=\"3\" data-d=\"0\"></canvas><canvas class=\"st\" data-v=\"{i}\" data-m=\"3\" data-d=\"1\"></canvas><div class=\"t small\">{}</div></section>\n",
            html(v.name),
            html(fr(v.name)?),
            html(&fr("strip")?.replace("{seed}", &seeds[0].to_string()))
        ));
        vars.push(format!("{{looks:[{}]}}", looks.join(",")));
    }

    let cmd = format!("cargo run -p screensaver --release --bin entry-board -- --seed {}", a.seed);
    let page = TEMPLATE
        .replace("__FONT__", &base64(FONT))
        .replace("__TITLE__", &html(title))
        .replace("__INTRO__", &html(intro))
        .replace("__BOXES__", &boxes)
        .replace("__CMD__", &html(&cmd))
        .replace("__UNPACK__", UNPACK_JS)
        .replace("__SHADE__", SHADE_JS)
        .replace("__FPS__", &FPS.to_string())
        .replace("__MAPS__", &format!("[{}]", maps.join(",")))
        .replace("__VARS__", &format!("[{}]", vars.join(",")));
    observe!(Info, "seeds {}, {}, {}, page of {} bytes (limit {MAX_BYTES})", seeds[0], seeds[1], seeds[2], page.len());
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
        for k in ["title", "intro", "seed", "light", "dark", "strip"] {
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
    fn a_thumbnail_takes_the_middle_of_each_block() {
        let e = Entry::new(1, &{ let mut p = Params::default(); p.entry_grain_px = THUMB_GRAIN; p }, SCREEN.0, SCREEN.1);
        let (frames, _) = thumb(&e);
        let all = entry_frames(&e, FPS);
        assert_eq!(frames.len(), THUMB.0 * THUMB.1);
        assert_eq!(frames[THUMB.0 + 1], all[6 * e.cols as usize + 6]);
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
.box { width: 100%; margin: 0 0 8px; background: #000; color: #d0d0d0; }
.t { padding: 10px 12px; }
h1 { margin: 0 0 6px; font-size: 16px; font-weight: 400; color: #fff; }
p { margin: 0; }
.name { margin-bottom: 4px; font-size: 13px; color: #fff; overflow-wrap: anywhere; }
.small { font-size: 11px; color: #888; word-break: break-all; }
.grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 4px; padding: 0 12px; }
canvas { display: block; width: 100%; background: #000; }
canvas.th { aspect-ratio: 16/9; }
canvas.st { aspect-ratio: 1456/240; margin-top: 6px; }
canvas.st + canvas.st { margin-top: 4px; }
.g2 { margin-top: 4px; }
</style></head><body>
<main>
<section class="box"><div class="t"><h1>__TITLE__</h1><p>__INTRO__</p></div></section>
__BOXES__<section class="box"><div class="t small">__CMD__</div></section>
</main>
<script>
"use strict";
const FPS=__FPS__, HOLD=1.5;
const MAPS=__MAPS__;
const VARS=__VARS__;
const b64=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
__UNPACK__
__SHADE__
// The three thumbnails' maps are shared by the six variants, so each is unpacked once.
for(const m of MAPS){
  const n=m.cols*m.rows;
  m.arr=unpack(b64(m.arr),m.cols,n); m.place=unpack(b64(m.place),m.cols,n);
}
// One loop per variant: the longest of its four looks, then a hold in black.
for(const v of VARS){
  for(const L of v.looks)decodeLook(L);
  v.period=Math.max(...v.looks.map(L=>L.endf))/FPS+HOLD;
}
const dpr=window.devicePixelRatio||1;
// One canvas pixel is one device pixel: the backing store follows the CSS size and the device ratio.
// Gives 1 when the store changed, 0 when it did not, -1 when the canvas has no size yet.
function fitCanvas(cv){
  const w=Math.round(cv.clientWidth*dpr), h=Math.round(cv.clientHeight*dpr);
  if(!w||!h)return -1;
  if(cv.width===w&&cv.height===h)return 0;
  cv.width=w; cv.height=h; return 1;
}
function desktop(c,W,H,dark){
  const g=c.createLinearGradient(0,0,W,H);
  if(dark){ g.addColorStop(0,"#232a37"); g.addColorStop(0.45,"#1c1e24"); g.addColorStop(1,"#2a2520"); }
  else { g.addColorStop(0,"#6f86a3"); g.addColorStop(1,"#c9b896"); }
  c.fillStyle=g; c.fillRect(0,0,W,H);
  let nw=0;
  const win=(x,y,w,h,n)=>{
    const term=dark&&nw++===1;
    if(dark){
      c.save(); c.shadowColor="rgba(0,0,0,.5)"; c.shadowBlur=14*dpr; c.shadowOffsetY=4*dpr;
      c.fillStyle="#3a3a3a"; c.fillRect(x*W-dpr,y*H-dpr,w*W+2*dpr,h*H+2*dpr); c.restore();
    }
    c.fillStyle=dark?(term?"#0c0c0c":"#202020"):"#e4e5e7"; c.fillRect(x*W,y*H,w*W,h*H);
    c.fillStyle=dark?(term?"#1a1a1a":"#2b2b2b"):"#cdd0d4"; c.fillRect(x*W,y*H,w*W,9*dpr);
    if(dark){ c.fillStyle="#383838"; c.fillRect(x*W,y*H+9*dpr,w*W,dpr); }
    c.fillStyle=dark?(term?"#3c3f44":"#4a4d52"):"#b3b7bc";
    for(let k=0;k<n;k++)c.fillRect(x*W+8*dpr,y*H+(18+9*k)*dpr,w*W*(0.8-0.15*k)-16*dpr,3*dpr);
  };
  win(0.10,0.10,0.38,0.52,4); win(0.30,0.24,0.42,0.52,3);
  c.fillStyle=dark?"rgba(12,12,14,.85)":"rgba(20,22,26,.72)"; c.fillRect(0,H-20*dpr,W,20*dpr);
  c.fillStyle=dark?"rgba(200,202,206,.55)":"rgba(220,222,226,.75)";
  for(let k=0;k<5;k++)c.fillRect(W/2-(5*16*dpr)/2+k*16*dpr+3*dpr,H-15*dpr,10*dpr,10*dpr);
}
const hasIO="IntersectionObserver" in window;
const byCanvas=new Map();
const io=hasIO?new IntersectionObserver(es=>{ for(const e of es)byCanvas.get(e.target).vis=e.isIntersecting; }):null;
const cells=Array.from(document.querySelectorAll("canvas[data-v]")).map(cv=>{
  const m=MAPS[+cv.dataset.m], v=VARS[+cv.dataset.v];
  const off=document.createElement("canvas"); off.width=m.cols; off.height=m.rows;
  const octx=off.getContext("2d"), img=octx.createImageData(m.cols,m.rows);
  const c={cv,ctx:cv.getContext("2d"),m,v,L:v.looks[+cv.dataset.m],off,octx,img,px:new Uint32Array(img.data.buffer),vis:!hasIO,key:-1,offF:-1,dark:+cv.dataset.d===1};
  byCanvas.set(cv,c);
  if(io)io.observe(cv);
  return c;
});
function draw(c,s){
  // Past the look's end every grain is black, so the frame stops counting there and nothing is redrawn.
  const f=Math.min(c.L.endf,Math.floor((s%c.v.period)*FPS));
  const r=fitCanvas(c.cv);
  if(r<0||(r===0&&c.key===f))return;
  c.key=f;
  const W=c.cv.width, H=c.cv.height, ctx=c.ctx;
  ctx.setTransform(1,0,0,1,0,0);
  desktop(ctx,W,H,c.dark);
  if(f!==c.offF){
    shadeInto(c.px,c.m.arr,c.m.place,c.m.cols,f,c.L);
    c.octx.putImageData(c.img,0,0); c.offF=f;
  }
  ctx.imageSmoothingEnabled=false;
  ctx.drawImage(c.off,0,0,W,H);
}
let t0=null;
function loop(now){
  if(t0===null)t0=now;
  const s=(now-t0)/1000;
  for(const c of cells)if(c.vis)draw(c,s);
  requestAnimationFrame(loop);
}
requestAnimationFrame(loop);
</script>
</body></html>
"##;
