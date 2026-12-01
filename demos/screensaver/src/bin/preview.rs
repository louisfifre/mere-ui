//! Writes one self-contained HTML file that plays the core in a browser: a tool to look at it, not a product.
//! The page replays precomputed frames (cover frame per cell, then the marks), so it holds no copy of the logic.

use mere_log::{Level, observe};
use screensaver::{Params, Saver};
use std::fmt::Write as _;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const FPS: u32 = 30;
const FONT: &[u8] = include_bytes!("../../../../fonts/IBMPlexMono-Regular-Latin1.woff2");
const USAGE: &str = "usage: preview [--out PATH] [--seed N] [--width PX] [--height PX] [--scene-seconds S] [--set NAME=VALUE]...";

struct Args {
    out: String,
    seed: u64,
    width: u32,
    height: u32,
    scene_seconds: f64,
    sets: Vec<(String, f32)>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let mut a = Args { out: "target/screensaver/preview.html".into(), seed: nanos, width: 1920, height: 1080, scene_seconds: 40.0, sets: vec![] };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--out" => a.out = value()?,
            "--seed" => a.seed = value()?.parse().map_err(|_| "bad --seed".to_string())?,
            "--width" => a.width = value()?.parse().map_err(|_| "bad --width".to_string())?,
            "--height" => a.height = value()?.parse().map_err(|_| "bad --height".to_string())?,
            "--scene-seconds" => a.scene_seconds = value()?.parse().map_err(|_| "bad --scene-seconds".to_string())?,
            "--set" => {
                let v = value()?;
                let (n, x) = v.split_once('=').ok_or_else(|| format!("--set wants NAME=VALUE, got `{v}`"))?;
                let x: f32 = x.parse().map_err(|_| format!("parameter `{n}`: `{x}` is not a number"))?;
                a.sets.push((n.to_string(), x));
            }
            _ => return Err(String::new()),
        }
    }
    Ok(a)
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char)
            } else {
                s.push('=')
            }
        }
    }
    s
}

/// A JS/HTML-safe string literal: anything but plain letters and digits becomes a \u escape.
fn js_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == ' ' || c == '.' || c == '_' || c == '-' || c == '=' {
            o.push(c)
        } else {
            let _ = write!(o, "\\u{{{:x}}}", c as u32);
        }
    }
    o + "\""
}

fn run(a: &Args) -> Result<(), String> {
    let mut p = Params::default();
    for (n, v) in &a.sets {
        p.set(n, *v)?;
    }
    let (cols, rows) = Saver::grid_for(&p, a.width, a.height);
    if cols == 0 || rows == 0 {
        return Err(format!("the grid is empty ({cols}x{rows})"));
    }
    let saver = Saver::new(a.seed, &p, a.width, a.height);
    let end = saver.entry_end();
    let mut frame = saver.frame(0.0);
    let n_cells = cols as usize * rows as usize;
    // The frame no longer holds the entry: a cell's cover frame is when the grain square under its centre turns.
    let entry = saver.entry();
    let cover: Vec<u16> = (0..n_cells)
        .map(|i| {
            let (c, r) = ((i % cols as usize) as f32, (i / cols as usize) as f32);
            let gx = (((c + 0.5) * p.cell_px / entry.grain as f32) as u32).min(entry.cols - 1);
            let gy = (((r + 0.5) * p.cell_px / entry.grain as f32) as u32).min(entry.rows - 1);
            let at = entry.arrivals()[(gy * entry.cols + gx) as usize] as f64;
            ((at * FPS as f64).ceil() as u32).min(u16::MAX as u32 - 1) as u16
        })
        .collect();
    let (mut marks, mut starts) = (Vec::<u8>::new(), Vec::<u8>::new());
    let mut glyphs = String::new();
    let (mut count, mut total) = (0u32, 0u32);
    let mut k = 0u32;
    while (k as f64 / FPS as f64) <= end + a.scene_seconds {
        saver.frame_into(k as f64 / FPS as f64, &mut frame);
        starts.extend(total.to_le_bytes());
        for (i, c) in frame.cells.iter().enumerate() {
            if c.glyph != ' ' {
                let g = glyphs.chars().position(|x| x == c.glyph).unwrap_or_else(|| {
                    glyphs.push(c.glyph);
                    glyphs.chars().count() - 1
                });
                marks.extend((i as u16).to_le_bytes());
                marks.push(g as u8);
                marks.push(c.grey);
                total += 1;
            }
        }
        count += 1;
        k += 1;
    }
    starts.extend(total.to_le_bytes());
    let cover_bytes: Vec<u8> = cover.iter().flat_map(|c| c.to_le_bytes()).collect();

    let entries = p.entries();
    let get = |n: &str| entries.iter().find(|e| e.0 == n).map(|e| e.1).unwrap_or(0.0);
    let params_js: Vec<String> = entries.iter().map(|(n, v)| format!("[{},{}]", js_str(n), js_str(&v.to_string()))).collect();
    let mut cmd = format!("cargo run -p screensaver --release --bin preview -- --seed {}", a.seed);
    if (a.width, a.height) != (1920, 1080) {
        let _ = write!(cmd, " --width {} --height {}", a.width, a.height);
    }
    for (n, v) in &a.sets {
        let _ = write!(cmd, " --set {n}={v}");
    }
    let side = format!("{:?}", saver.side());
    let html = TEMPLATE
        .replace("__FONT__", &base64(FONT))
        .replace("__COVER__", &base64(&cover_bytes))
        .replace("__MARKS__", &base64(&marks))
        .replace("__STARTS__", &base64(&starts))
        .replace("__COLS__", &cols.to_string())
        .replace("__ROWS__", &rows.to_string())
        .replace("__CELL__", &get("cell_px").to_string())
        .replace("__GLYPHPX__", &get("glyph_px").to_string())
        .replace("__FPS__", &FPS.to_string())
        .replace("__ENDFRAME__", &((end * FPS as f64).ceil() as u32).to_string())
        .replace("__GLYPHS__", &js_str(&glyphs))
        .replace("__SEED__", &a.seed.to_string())
        .replace("__SIDE__", &js_str(&side))
        .replace("__CMD__", &js_str(&cmd))
        .replace("__PARAMS__", &format!("[{}]", params_js.join(",")));
    let path = std::path::Path::new(&a.out);
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create the folder of the output: {e}"))?;
    }
    std::fs::write(path, &html).map_err(|e| format!("cannot write the output: {e}"))?;
    let full = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    observe!(Info, "seed {}, entry from the {side} side, grid {cols}x{rows}, {count} frames", a.seed);
    observe!(Info, "wrote {} ({} KB)", full.display(), html.len().div_ceil(1024));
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

const TEMPLATE: &str = r##"<!doctype html>
<html><head><meta charset="utf-8"><title>Screensaver preview</title>
<!-- IBM Plex Mono, copyright IBM Corp., SIL Open Font License 1.1 -->
<style>
@font-face { font-family: "Plex"; src: url(data:font/woff2;base64,__FONT__) format("woff2"); font-weight: 400; }
html,body { margin:0; height:100%; background:#0b0b0b; overflow:hidden; font-family:"Plex",monospace; }
#stage { position:absolute; left:50%; top:50%; overflow:hidden; transform-origin:center center; }
#stage > * { position:absolute; }
#wall { inset:0; background:linear-gradient(135deg,#6f86a3 0%,#9aa3ad 45%,#c9b896 100%); }
.win { background:#e9e9ea; border:1px solid #8a8f96; box-shadow:0 4px 14px rgba(0,0,0,.25); }
.win .bar { height:22px; background:#d3d6da; border-bottom:1px solid #b5b9be; }
.win .ln { height:6px; margin:10px 14px; background:#b9bcc1; border-radius:3px; }
#w1 { left:10%; top:12%; width:38%; height:46%; }
#w2 { left:30%; top:26%; width:42%; height:48%; }
#task { left:0; right:0; bottom:0; height:48px; background:rgba(20,22,26,.72); display:flex; justify-content:center; align-items:center; gap:12px; }
#task i { width:22px; height:22px; background:rgba(220,222,226,.75); border-radius:4px; }
canvas { left:0; top:0; }
#ui { position:fixed; top:0; right:0; z-index:5; max-width:340px; background:#101010; color:#8a8a8a; font:11px "Plex",monospace; padding:6px 8px; }
#ui button { font:11px "Plex",monospace; color:#9a9a9a; background:#181818; border:1px solid #2a2a2a; padding:2px 6px; margin:0 2px 3px 0; cursor:pointer; }
#ui button.on { color:#d0d0d0; border-color:#555; }
#ui details { margin-top:4px; max-height:60vh; overflow:auto; }
#ui pre { margin:4px 0; white-space:pre-wrap; word-break:break-all; user-select:all; }
</style></head><body>
<div id="stage">
<div id="wall"></div>
<div class="win" id="w1"><div class="bar"></div><div class="ln"></div><div class="ln" style="width:60%"></div><div class="ln" style="width:75%"></div></div>
<div class="win" id="w2"><div class="bar"></div><div class="ln"></div><div class="ln" style="width:80%"></div><div class="ln" style="width:45%"></div><div class="ln" style="width:65%"></div></div>
<div id="task"><i></i><i></i><i></i><i></i><i></i></div>
<canvas id="cv"></canvas>
</div>
<div id="ui">
<div><button id="bReplay">Replay (R)</button><button id="bPause">Pause (Space)</button><button id="bFit">Fit (F)</button></div>
<div><button data-sp="0.5">0.5x (1)</button><button data-sp="1" class="on">1x (2)</button><button data-sp="2">2x (3)</button> <span id="tm"></span></div>
<details><summary>Parameters</summary><pre id="info"></pre></details>
</div>
<script>
"use strict";
const COLS=__COLS__, ROWS=__ROWS__, CELL=__CELL__, GPX=__GLYPHPX__, FPS=__FPS__, ENDF=__ENDFRAME__;
const GLYPHS=Array.from(__GLYPHS__), SEED="__SEED__", SIDE=__SIDE__, CMD=__CMD__, PARAMS=__PARAMS__;
const b64=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
const COVER_B=b64("__COVER__"), MARKS=b64("__MARKS__"), STARTS_B=b64("__STARTS__");
const cover=new Uint16Array(COLS*ROWS); for(let i=0;i<cover.length;i++)cover[i]=COVER_B[2*i]|COVER_B[2*i+1]<<8;
const nStarts=STARTS_B.length/4, starts=new Uint32Array(nStarts);
for(let i=0;i<nStarts;i++)starts[i]=(STARTS_B[4*i]|STARTS_B[4*i+1]<<8|STARTS_B[4*i+2]<<16|STARTS_B[4*i+3]<<24)>>>0;
const NF=nStarts-1;
const W=COLS*CELL, H=ROWS*CELL;
const stage=document.getElementById("stage"), cv=document.getElementById("cv"), ctx=cv.getContext("2d");
const dpr=window.devicePixelRatio||1;
cv.style.width=W+"px"; cv.style.height=H+"px"; cv.width=Math.round(W*dpr); cv.height=Math.round(H*dpr);
ctx.scale(dpr,dpr);
stage.style.width=W+"px"; stage.style.height=H+"px";
let fit=false;
function layout(){ const s=fit?Math.min(1,innerWidth/W,innerHeight/H):1; stage.style.transform="translate(-50%,-50%) scale("+s+")"; }
addEventListener("resize",layout); layout();
document.getElementById("info").textContent="seed = "+SEED+"\nside = "+SIDE+"\ngrid = "+COLS+" x "+ROWS+"\n"+
  PARAMS.map(p=>p[0]+" = "+p[1]).join("\n")+"\n\n"+CMD;
function draw(f){
  ctx.clearRect(0,0,W,H);
  ctx.fillStyle="#000";
  if(f<ENDF){
    for(let i=0;i<cover.length;i++) if(cover[i]<=f){ ctx.fillRect((i%COLS)*CELL,Math.floor(i/COLS)*CELL,CELL,CELL); }
  } else ctx.fillRect(0,0,W,H);
  ctx.font=GPX+"px Plex, monospace"; ctx.textAlign="center"; ctx.textBaseline="middle";
  for(let m=starts[f];m<starts[f+1];m++){
    const i=MARKS[4*m]|MARKS[4*m+1]<<8, g=MARKS[4*m+3];
    ctx.fillStyle="rgb("+g+","+g+","+g+")";
    ctx.fillText(GLYPHS[MARKS[4*m+2]],(i%COLS+0.5)*CELL,(Math.floor(i/COLS)+0.5)*CELL);
  }
}
let speed=1, paused=false, pos=0, last=null, hold=0;
// #t=SECONDS in the address starts the play there, to look at one moment of the scene again.
const at=/t=([\d.]+)/.exec(location.hash); if(at)pos=Math.min(+at[1],(NF-1)/FPS);
const tm=document.getElementById("tm");
function tick(now){
  if(last!==null && !paused){
    const dt=(now-last)/1000;
    if(hold>0){ hold-=dt; if(hold<=0){pos=0;hold=0;} }
    else { pos+=dt*speed; if(Math.floor(pos*FPS)>=NF-1){ pos=(NF-1)/FPS; hold=2; } }
  }
  last=now;
  const f=Math.min(NF-1,Math.floor(pos*FPS+1e-9));
  draw(f);
  const sec=f<ENDF?f/FPS:(f-ENDF)/FPS;
  tm.textContent=(f<ENDF?"entry ":"scene ")+sec.toFixed(1)+" s";
  requestAnimationFrame(tick);
}
function replay(){ pos=0; hold=0; paused=false; label(); }
function label(){ document.getElementById("bPause").textContent=(paused?"Play":"Pause")+" (Space)"; }
function setSpeed(s){ speed=s; document.querySelectorAll("[data-sp]").forEach(b=>b.classList.toggle("on",+b.dataset.sp===s)); }
function setFit(){ fit=!fit; document.getElementById("bFit").classList.toggle("on",fit); layout(); }
function togglePause(){ paused=!paused; label(); }
document.getElementById("bReplay").onclick=replay;
document.getElementById("bPause").onclick=togglePause;
document.getElementById("bFit").onclick=setFit;
document.querySelectorAll("[data-sp]").forEach(b=>b.onclick=()=>setSpeed(+b.dataset.sp));
addEventListener("keydown",e=>{
  if(e.ctrlKey||e.metaKey||e.altKey)return;
  const k=e.key.toLowerCase();
  if(k==="r")replay(); else if(k===" "){e.preventDefault();togglePause();}
  else if(k==="1")setSpeed(0.5); else if(k==="2")setSpeed(1); else if(k==="3")setSpeed(2);
  else if(k==="f")setFit();
  else if(k==="h"){const u=document.getElementById("ui");u.style.display=u.style.display==="none"?"":"none";}
});
let started=false;
function start(){ if(started)return; started=true; requestAnimationFrame(tick); }
setTimeout(start,1000);
(document.fonts&&document.fonts.load?document.fonts.load(GPX+"px Plex"):Promise.resolve()).then(start,start);
</script>
</body></html>
"##;
