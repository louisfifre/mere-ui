//! Writes the board: one small self-contained HTML page for a phone, where the entry and each variant of the
//! scene play in a loop in their own box. Like the preview it replays data the core computed and holds no copy
//! of its logic. All its text is French, kept in `TEXT_FR`.

mod shared;

use mere_log::{Level, observe};
use screensaver::variants::VARIANTS;
use screensaver::{Entry, Frame, Params, Saver, Side};
use shared::{FONT, UNPACK_JS, base64, entry_frames, js_str, pack_rows, scene_frame_count, scene_marks};
use std::time::Instant;

/// French text by English key: `title`, `intro`, `entry_caption` (with `{grain}`), and one key per variant name
/// for its question. The page shows nothing that is not here.
const TEXT_FR: &[(&str, &str)] = &[
    ("title", "Écran de veille : planche"),
    ("intro", "Chaque boîte joue en boucle. Les caractères sont à leur taille réelle ; l'entrée est au grain réel de l'écran. Une boîte ne montre qu'un morceau de l'écran, pris là où il se passe le plus : l'écran entier reste surtout noir."),
    (
        "entry_caption",
        "L'entrée, au grain de {grain} pixels de l'écran, sur un faux bureau : elle part d'un côté, s'étend à vitesses inégales jusqu'au noir.",
    ),
    ("reference", "La première scène, gardée telle quelle pour y comparer les autres."),
    ("brighter", "Des gris plus clairs, de 40 à 170 sur 255 : les flux se lisent-ils sans attirer l'œil ?"),
    ("fine-cells", "Des cellules plus petites, de 16 px avec des glyphes de 10 px : des lignes plus fines, ou une poussière de marques ?"),
    ("few-long", "Huit traînées longues, lentes et courbes au lieu de dix-huit courtes : plus calme, ou plus présent ?"),
    ("shoals", "Des flux en bancs de six plutôt que seuls : un groupe se lit-il mieux que des lignes éparses ?"),
    ("code", "Des caractères de code à la place des traits de direction : plus proche de « pixel, caractère, code », ou trop chargé ?"),
];

/// A page this big or bigger is refused: the conversation that shows it has a limit.
const MAX_BYTES: usize = 450 * 1024;
/// The entry's map: 1456 = 728 x 2 (the widest frame at 2 device pixels per CSS pixel), 540 = 180 x 3 (its height at 3).
const ENTRY_MAP: (u32, u32) = (1456, 540);
/// The widest frame, and the variant canvas's height, in CSS pixels.
const FRAME_W: f32 = 728.0;
/// The narrowest frame, a phone's, in CSS pixels.
const PHONE_W: f32 = 360.0;
const VARIANT_H: f32 = 264.0;
const CLIP_SECONDS: f64 = 12.0;
const CLIP_FPS: u32 = 15;
const ENTRY_FPS: u32 = 30;
const USAGE: &str = "usage: board [--out PATH] [--seed N]\n  --seed N starts the search for a seed whose entry starts on the left at N (default 1)";

struct Args {
    out: String,
    seed: u64,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args { out: "target/screensaver/board.html".into(), seed: 1 };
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
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The clip and crop that show the most: among clip starts stepped by 4 s over the scene's first minute and
/// positions stepped by 4 cells, the one whose middle `seen` columns (what a phone shows of the crop, centred)
/// hold the most marks over the clip; ties go to the first. A real-size window of a mostly black screen is
/// often empty, and an empty box answers nothing.
fn busiest_clip(saver: &Saver, first: f64, fps: u32, cols: u16, rows: u16, seen: u16) -> (f64, (u16, u16, u16, u16)) {
    let (gc, gr) = saver.grid();
    let (cols, rows) = (cols.min(gc), rows.min(gr));
    let seen = seen.min(cols);
    let skip = (cols - seen) / 2;
    let mut frame = Frame::new(gc, gr);
    let (mut best, mut at) = (0u64, (first, 0u16, 0u16));
    let mut found = false;
    for step in 0..12 {
        let from = first + 4.0 * step as f64;
        let mut heat = vec![0u32; gc as usize * gr as usize];
        for k in 0..scene_frame_count(from, from + CLIP_SECONDS, fps) {
            saver.frame_into(saver.entry_end() + from + k as f64 / fps as f64, &mut frame);
            for (h, c) in heat.iter_mut().zip(&frame.cells) {
                *h += (c.glyph != ' ') as u32;
            }
        }
        for r in (0..=gr - rows).step_by(4) {
            for c in (0..=gc - cols).step_by(4) {
                let sum: u64 = (r..r + rows)
                    .map(|y| (c + skip..c + skip + seen).map(|x| heat[y as usize * gc as usize + x as usize] as u64).sum::<u64>())
                    .sum();
                if !found || sum > best {
                    (best, at, found) = (sum, (from, c, r), true);
                }
            }
        }
    }
    (at.0, (at.1, at.2, cols, rows))
}

fn run(a: &Args) -> Result<(), String> {
    for v in &VARIANTS {
        fr(v.name)?;
    }
    let (title, intro) = (fr("title")?, fr("intro")?);
    let p = Params::default();
    let mut seed = a.seed;
    let entry = loop {
        let e = Entry::new(seed, &p, ENTRY_MAP.0, ENTRY_MAP.1);
        if e.side == Side::Left {
            break e;
        }
        seed += 1;
    };
    let caption = fr("entry_caption")?.replace("{grain}", &entry.grain.to_string());
    let packed = pack_rows(&entry_frames(&entry, ENTRY_FPS), entry.cols as usize);
    let end_frame = ((p.entry_seconds + p.front_seconds) as f64 * ENTRY_FPS as f64).ceil() as u32;

    let (mut boxes, mut vars) = (String::new(), Vec::new());
    for (i, v) in VARIANTS.iter().enumerate() {
        let vp = v.params();
        let saver = Saver::new(seed, &vp, 3840, 2160);
        let (cols, rows) = ((FRAME_W / vp.cell_px).floor() as u16, (VARIANT_H / vp.cell_px).floor() as u16);
        let seen = (PHONE_W / vp.cell_px).floor() as u16;
        let (from, crop) = busiest_clip(&saver, vp.handover_seconds as f64, CLIP_FPS, cols, rows, seen);
        let to = from + CLIP_SECONDS;
        let (marks, starts, glyphs) = scene_marks(&saver, from, to, CLIP_FPS, crop);
        observe!(Info, "{}: clip from {from} s, crop col {} row {}, {}x{} cells, {} marks", v.name, crop.0, crop.1, crop.2, crop.3, marks.len() / 4);
        boxes.push_str(&format!(
            "<section class=\"box\"><div class=\"t\"><div class=\"name\">{}</div><p>{}</p></div><canvas class=\"v\" data-i=\"{i}\"></canvas></section>\n",
            html(v.name),
            html(fr(v.name)?)
        ));
        vars.push(format!(
            "{{cell:{},glyph:{},cols:{},rows:{},glyphs:{},marks:\"{}\",starts:\"{}\"}}",
            vp.cell_px,
            vp.glyph_px,
            crop.2,
            crop.3,
            js_str(&glyphs),
            base64(&marks),
            base64(&starts)
        ));
    }

    let cmd = format!("cargo run -p screensaver --release --bin board -- --seed {seed}");
    let page = TEMPLATE
        .replace("__FONT__", &base64(FONT))
        .replace("__UNPACK__", UNPACK_JS)
        .replace("__TITLE__", &html(title))
        .replace("__INTRO__", &html(intro))
        .replace("__CAPTION__", &html(&caption))
        .replace("__BOXES__", &boxes)
        .replace("__CMD__", &html(&cmd))
        .replace("__ENDFRAME__", &end_frame.to_string())
        .replace("__FRONTF__", &((p.front_seconds * ENTRY_FPS as f32).ceil() as u32).to_string())
        .replace("__FGREY__", &(p.front_grey.round().clamp(0.0, 255.0) as u32).to_string())
        .replace("__GRAIN__", &entry.grain.to_string())
        .replace("__ECOLS__", &entry.cols.to_string())
        .replace("__EROWS__", &entry.rows.to_string())
        .replace("__EFPS__", &ENTRY_FPS.to_string())
        .replace("__CLIPFPS__", &CLIP_FPS.to_string())
        .replace("__CLIPSECONDS__", &CLIP_SECONDS.to_string())
        .replace("__VARH__", &VARIANT_H.to_string())
        .replace("__ENTRY__", &base64(&packed))
        .replace("__VARS__", &format!("[{}]", vars.join(",")));
    observe!(Info, "seed {seed}, page of {} bytes (limit {MAX_BYTES})", page.len());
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
canvas { display: block; width: 100%; background: #000; }
canvas.e { height: 180px; }
canvas.v { height: __VARH__px; }
</style></head><body>
<main>
<section class="box"><div class="t"><h1>__TITLE__</h1><p>__INTRO__</p></div></section>
<section class="box"><div class="t"><p>__CAPTION__</p></div><canvas class="e" id="ce"></canvas></section>
__BOXES__<section class="box"><div class="t small">__CMD__</div></section>
</main>
<script>
"use strict";
const EFPS=__EFPS__, ENDF=__ENDFRAME__, FRONTF=__FRONTF__, FGREY=__FGREY__, GRAIN=__GRAIN__, ECOLS=__ECOLS__, EROWS=__EROWS__;
const CLIPFPS=__CLIPFPS__, CLIP=__CLIPSECONDS__, VARH=__VARH__, EH=180, HOLD=1.5;
const VARS=__VARS__;
const b64=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
__UNPACK__
const ARR=unpack(b64("__ENTRY__"),ECOLS,ECOLS*EROWS);
for(const v of VARS){
  v.marks=b64(v.marks); const sb=b64(v.starts); v.glyphs=Array.from(v.glyphs);
  v.starts=new Uint32Array(sb.length/4);
  for(let i=0;i<v.starts.length;i++)v.starts[i]=(sb[4*i]|sb[4*i+1]<<8|sb[4*i+2]<<16|sb[4*i+3]<<24)>>>0;
  v.nf=v.starts.length-1;
}
const dpr=window.devicePixelRatio||1;
// One canvas pixel is one device pixel: the backing store follows the box's width and the device ratio.
function fitCanvas(cv,h){
  const w=Math.round(cv.clientWidth*dpr), hh=Math.round(h*dpr);
  if(cv.width===w&&cv.height===hh)return false;
  cv.width=w; cv.height=hh; return true;
}
function desktop(c,W,H){
  const g=c.createLinearGradient(0,0,W,H); g.addColorStop(0,"#6f86a3"); g.addColorStop(1,"#c9b896");
  c.fillStyle=g; c.fillRect(0,0,W,H);
  const win=(x,y,w,h,n)=>{
    c.fillStyle="#e4e5e7"; c.fillRect(x*W,y*H,w*W,h*H);
    c.fillStyle="#cdd0d4"; c.fillRect(x*W,y*H,w*W,9*dpr);
    c.fillStyle="#b3b7bc";
    for(let k=0;k<n;k++)c.fillRect(x*W+8*dpr,y*H+(18+9*k)*dpr,w*W*(0.8-0.15*k)-16*dpr,3*dpr);
  };
  win(0.10,0.10,0.38,0.52,4); win(0.30,0.24,0.42,0.52,3);
  c.fillStyle="rgba(20,22,26,.72)"; c.fillRect(0,H-20*dpr,W,20*dpr);
  c.fillStyle="rgba(220,222,226,.75)";
  for(let k=0;k<5;k++)c.fillRect(W/2-(5*16*dpr)/2+k*16*dpr+3*dpr,H-15*dpr,10*dpr,10*dpr);
}
const ce=document.getElementById("ce"), ectx=ce.getContext("2d");
const off=document.createElement("canvas"); off.width=ECOLS; off.height=EROWS;
const octx=off.getContext("2d"), img=octx.createImageData(ECOLS,EROWS), px=new Uint32Array(img.data.buffer);
const FRONT_PX=(0xFF000000|FGREY<<16|FGREY<<8|FGREY)>>>0;
let ekey=null, offF=-1;
function drawEntry(T){
  const f=Math.min(ENDF,Math.floor(T*EFPS));
  const changed=fitCanvas(ce,EH);
  if(!changed&&ekey===f)return;
  ekey=f;
  const W=ce.width, H=ce.height;
  ectx.setTransform(1,0,0,1,0,0);
  if(f>=ENDF){ ectx.fillStyle="#000"; ectx.fillRect(0,0,W,H); return; }
  desktop(ectx,W,H);
  if(f!==offF){
    for(let i=0;i<ARR.length;i++){ const a=ARR[i]; px[i]=f<a?0:(f<a+FRONTF?FRONT_PX:0xFF000000); }
    octx.putImageData(img,0,0); offF=f;
  }
  ectx.imageSmoothingEnabled=false;
  ectx.drawImage(off,0,Math.round((H-EROWS*GRAIN)/2),ECOLS*GRAIN,EROWS*GRAIN);
}
const cvs=Array.from(document.querySelectorAll("canvas.v"));
function drawVariant(cv,T){
  const v=VARS[+cv.dataset.i], c=cv.getContext("2d");
  const f=Math.min(v.nf-1,Math.floor(T*CLIPFPS));
  const a=Math.max(0,Math.min(1,T/0.5,(CLIP-T)/0.5));
  const changed=fitCanvas(cv,VARH);
  const key=f+":"+a.toFixed(2);
  if(!changed&&cv.dataset.key===key)return;
  cv.dataset.key=key;
  c.setTransform(1,0,0,1,0,0); c.globalAlpha=1; c.fillStyle="#000"; c.fillRect(0,0,cv.width,cv.height);
  c.setTransform(dpr,0,0,dpr,0,0); c.globalAlpha=a;
  const x0=(cv.clientWidth-v.cols*v.cell)/2, y0=(VARH-v.rows*v.cell)/2;
  c.font=v.glyph+"px Plex, monospace"; c.textAlign="center"; c.textBaseline="middle";
  for(let m=v.starts[f];m<v.starts[f+1];m++){
    const i=v.marks[4*m]|v.marks[4*m+1]<<8, g=v.marks[4*m+3];
    c.fillStyle="rgb("+g+","+g+","+g+")";
    c.fillText(v.glyphs[v.marks[4*m+2]],x0+(i%v.cols+0.5)*v.cell,y0+(Math.floor(i/v.cols)+0.5)*v.cell);
  }
  c.globalAlpha=1;
}
let t0=null;
function loop(now){
  if(t0===null)t0=now;
  const s=(now-t0)/1000;
  drawEntry(s%(ENDF/EFPS+HOLD));
  for(const cv of cvs)drawVariant(cv,s%CLIP);
  requestAnimationFrame(loop);
}
let started=false;
function start(){ if(started)return; started=true; requestAnimationFrame(loop); }
setTimeout(start,1000);
(document.fonts&&document.fonts.load?document.fonts.load("13px Plex"):Promise.resolve()).then(start,start);
</script>
</body></html>
"##;
