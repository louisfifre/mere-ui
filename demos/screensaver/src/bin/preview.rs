//! Writes one self-contained HTML file that plays the core in a browser: a tool to look at it, not a product.
//! The page replays precomputed data: per seed the entry's arrival frames and place bytes, per entry variant
//! the look baked into tables, then each scene variant's marks, so it holds no copy of the logic.

mod shared;

use mere_log::{Level, observe};
use screensaver::variants::{ENTRY_VARIANTS, VARIANTS};
use screensaver::{Entry, Params, Saver};
use shared::{FONT, SHADE_JS, UNPACK_JS, base64, drawn_text, entry_frames, js_str, look_js, pack_rows, place_bytes, scene_marks};
use std::fmt::Write as _;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const FPS: u32 = 30;
const DEFAULT_SIZE: (u32, u32) = (3840, 2160);
const DEFAULT_SCENE_SECONDS: f64 = 30.0;
const DEFAULT_SEEDS: usize = 8;
const USAGE: &str = "usage: preview [--out PATH] [--seed N] [--seeds N] [--width PX] [--height PX] [--scene-seconds S] [--set NAME=VALUE]...\n  width and height are the display's size in device pixels";

struct Args {
    out: String,
    seed: u64,
    seeds: usize,
    width: u32,
    height: u32,
    scene_seconds: f64,
    sets: Vec<(String, f32)>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let mut a = Args {
        out: "target/screensaver/preview.html".into(),
        seed: nanos,
        seeds: DEFAULT_SEEDS,
        width: DEFAULT_SIZE.0,
        height: DEFAULT_SIZE.1,
        scene_seconds: DEFAULT_SCENE_SECONDS,
        sets: vec![],
    };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--out" => a.out = value()?,
            "--seed" => a.seed = value()?.parse().map_err(|_| "bad --seed".to_string())?,
            "--seeds" => {
                a.seeds = value()?.parse().map_err(|_| "bad --seeds".to_string())?;
                if a.seeds == 0 {
                    return Err("--seeds must be at least 1".into());
                }
            }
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

fn run(a: &Args) -> Result<(), String> {
    if a.width == 0 || a.height == 0 {
        return Err("the display has no size".into());
    }
    let prep = Instant::now();
    let mut p = Params::default();
    for (n, v) in &a.sets {
        p.set(n, *v)?;
    }
    let seeds: Vec<u64> = (0..a.seeds).map(|k| a.seed.wrapping_add(k as u64)).collect();
    let mut seed_js = Vec::new();
    let mut grid = None;
    for &seed in &seeds {
        let entry = Entry::new(seed, &p, a.width, a.height);
        grid.get_or_insert((entry.grain, entry.cols, entry.rows));
        let arr = pack_rows(&entry_frames(&entry, FPS), entry.cols as usize);
        let place = pack_rows(&place_bytes(&entry), entry.cols as usize);
        let (mut looks, mut drawn) = (Vec::new(), Vec::new());
        for v in &ENTRY_VARIANTS {
            let mut vp = Params::default();
            v.apply(&mut vp)?;
            for (n, x) in &a.sets {
                vp.set(n, *x)?;
            }
            let e = Entry::new(seed, &vp, a.width, a.height);
            looks.push(look_js(&e, FPS));
            drawn.push(js_str(&drawn_text(&e)));
        }
        seed_js.push(format!(
            "{{seed:\"{seed}\",arr:\"{}\",place:\"{}\",looks:[{}],drawn:[{}]}}",
            base64(&arr),
            base64(&place),
            looks.join(","),
            drawn.join(",")
        ));
    }
    let (grain, ecols, erows) = grid.ok_or("no seed")?;
    let evars: Vec<String> = ENTRY_VARIANTS.iter().map(|v| format!("{{name:{},question:{}}}", js_str(v.name), js_str(v.question))).collect();
    let prep_secs = prep.elapsed().as_secs_f64();

    // Each variant's own changes first, then the person's `--set` over them.
    let mut vars = Vec::new();
    let mut total_marks = 0usize;
    for v in &VARIANTS {
        let mut vp = v.params();
        for (n, x) in &a.sets {
            vp.set(n, *x)?;
        }
        let (cols, rows) = Saver::grid_for(&vp, a.width, a.height);
        if cols == 0 || rows == 0 || cols as usize * rows as usize > 65536 {
            return Err(format!("variant {}: a grid of {cols}x{rows} cells is empty or too large", v.name));
        }
        let saver = Saver::new(a.seed, &vp, a.width, a.height);
        let (marks, starts, glyphs) = scene_marks(&saver, 0.0, a.scene_seconds, FPS, (0, 0, cols, rows));
        total_marks += marks.len() / 4;
        vars.push(format!(
            "{{name:{},question:{},cell:{},gpx:{},cols:{cols},rows:{rows},glyphs:{},marks:\"{}\",starts:\"{}\"}}",
            js_str(v.name),
            js_str(v.question),
            vp.cell_px,
            vp.glyph_px,
            js_str(&glyphs),
            base64(&marks),
            base64(&starts)
        ));
    }

    let entries = p.entries();
    let params_js: Vec<String> = entries.iter().map(|(n, v)| format!("[{},{}]", js_str(n), js_str(&v.to_string()))).collect();
    let mut cmd = format!("cargo run -p screensaver --release --bin preview -- --seed {}", a.seed);
    if a.seeds != DEFAULT_SEEDS {
        let _ = write!(cmd, " --seeds {}", a.seeds);
    }
    if (a.width, a.height) != DEFAULT_SIZE {
        let _ = write!(cmd, " --width {} --height {}", a.width, a.height);
    }
    if a.scene_seconds != DEFAULT_SCENE_SECONDS {
        let _ = write!(cmd, " --scene-seconds {}", a.scene_seconds);
    }
    for (n, v) in &a.sets {
        let _ = write!(cmd, " --set {n}={v}");
    }
    let seed_list = seeds.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
    let html = TEMPLATE
        .replace("__FONT__", &base64(FONT))
        .replace("__UNPACK__", UNPACK_JS)
        .replace("__SHADE__", SHADE_JS)
        .replace("__WIDTH__", &a.width.to_string())
        .replace("__HEIGHT__", &a.height.to_string())
        .replace("__FPS__", &FPS.to_string())
        .replace("__GRAIN__", &grain.to_string())
        .replace("__ECOLS__", &ecols.to_string())
        .replace("__EROWS__", &erows.to_string())
        .replace("__SEEDLIST__", &js_str(&seed_list))
        .replace("__CMD__", &js_str(&cmd))
        .replace("__PARAMS__", &format!("[{}]", params_js.join(",")))
        .replace("__SEEDS__", &format!("[{}]", seed_js.join(",")))
        .replace("__EVARS__", &format!("[{}]", evars.join(",")))
        .replace("__VARS__", &format!("[{}]", vars.join(",")));
    let path = std::path::Path::new(&a.out);
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create the folder of the output: {e}"))?;
    }
    std::fs::write(path, &html).map_err(|e| format!("cannot write the output: {e}"))?;
    let full = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    observe!(
        Info,
        "{} seeds from {}, {} entry variants, grain {grain} px, {ecols}x{erows} squares, {} scene variants, {total_marks} marks",
        seeds.len(),
        a.seed,
        ENTRY_VARIANTS.len(),
        VARIANTS.len()
    );
    observe!(Info, "prepared the entries in {prep_secs:.2} s");
    observe!(Info, "wrote {} ({} bytes, {} KB)", full.display(), html.len(), html.len().div_ceil(1024));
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
<html lang="en"><head><meta charset="utf-8"><title>Screensaver preview</title>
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
#stage.dark #wall { background:linear-gradient(135deg,#232a37 0%,#1c1e24 45%,#2a2520 100%); }
#stage.dark .win { background:#202020; border-color:#3a3a3a; box-shadow:0 4px 14px rgba(0,0,0,.5); }
#stage.dark .win .bar { background:#2b2b2b; border-bottom-color:#383838; }
#stage.dark .win .ln { background:#4a4d52; }
#stage.dark #w2 { background:#0c0c0c; }
#stage.dark #w2 .bar { background:#1a1a1a; }
#stage.dark #w2 .ln { background:#3c3f44; }
#stage.dark #task { background:rgba(12,12,14,.85); }
#stage.dark #task i { background:rgba(200,202,206,.55); }
canvas { left:0; top:0; }
#ui { position:fixed; top:0; right:0; z-index:5; max-width:340px; background:#101010; color:#8a8a8a; font:11px "Plex",monospace; padding:6px 8px; }
#ui button { font:11px "Plex",monospace; color:#9a9a9a; background:#181818; border:1px solid #2a2a2a; padding:2px 6px; margin:0 2px 3px 0; cursor:pointer; }
#ui button.on { color:#d0d0d0; border-color:#555; }
#ui details { margin-top:4px; max-height:60vh; overflow:auto; }
#ui pre { margin:4px 0; white-space:pre-wrap; word-break:break-all; user-select:all; }
#vq, #vq0 { margin:2px 0 4px; color:#8a8a8a; }
#vn, #en { color:#d0d0d0; }
#lab { position:fixed; left:8px; bottom:8px; z-index:6; font:11px "Plex",monospace; color:#6a6a6a; text-shadow:0 0 2px #000,0 0 5px #000; pointer-events:none; }
</style></head><body>
<div id="stage">
<div id="wall"></div>
<div class="win" id="w1"><div class="bar"></div><div class="ln"></div><div class="ln" style="width:60%"></div><div class="ln" style="width:75%"></div></div>
<div class="win" id="w2"><div class="bar"></div><div class="ln"></div><div class="ln" style="width:80%"></div><div class="ln" style="width:45%"></div><div class="ln" style="width:65%"></div></div>
<div id="task"><i></i><i></i><i></i><i></i><i></i></div>
<canvas id="cv"></canvas>
</div>
<div id="ui">
<div><button id="bReplay">Replay (R)</button><button id="bPause">Pause (Space)</button><button id="bFit">Fit (F)</button> <span id="tm"></span></div>
<div><button data-sp="0.5">0.5x ([)</button><button data-sp="1" class="on">1x (\)</button><button data-sp="2">2x (])</button></div>
<div id="eb"></div><div><button id="bSeed">New seed (N)</button></div>
<div><button id="bDesk">Desktop: light (D)</button></div>
<div id="vb"></div>
<div><span id="en"></span></div><div id="vq0"></div>
<div><span id="vn"></span></div><div id="vq"></div>
<details><summary>Parameters</summary><pre id="info"></pre></details>
</div>
<div id="lab"></div>
<script>
"use strict";
// WIDTH and HEIGHT are the display's size in device pixels; the stage is that size in CSS pixels at the display's own scale.
const WIDTH=__WIDTH__, HEIGHT=__HEIGHT__, FPS=__FPS__;
const GRAIN=__GRAIN__, ECOLS=__ECOLS__, EROWS=__EROWS__;
const SEEDLIST=__SEEDLIST__, CMD=__CMD__, PARAMS=__PARAMS__;
const VARS=__VARS__, SEEDS=__SEEDS__, EVARS=__EVARS__;
const b64=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
__UNPACK__
__SHADE__
for(const S of SEEDS)for(const L of S.looks)decodeLook(L);
for(const v of VARS){
  v.marks=b64(v.marks); const sb=b64(v.starts); v.glyphs=Array.from(v.glyphs);
  v.starts=new Uint32Array(sb.length/4);
  for(let i=0;i<v.starts.length;i++)v.starts[i]=(sb[4*i]|sb[4*i+1]<<8|sb[4*i+2]<<16|sb[4*i+3]<<24)>>>0;
  v.nf=v.starts.length-1;
}
let sIdx=0, eIdx=0, cur=0;
// A seed's tables are unpacked when it is first shown.
function seedNow(){
  const S=SEEDS[sIdx];
  if(!S.A){ S.A=unpack(b64(S.arr),ECOLS,ECOLS*EROWS); S.P=unpack(b64(S.place),ECOLS,ECOLS*EROWS); }
  return S;
}
const endF=()=>SEEDS[sIdx].looks[eIdx].endf;
const dpr=window.devicePixelRatio||1;
const W=WIDTH/dpr, H=HEIGHT/dpr;
const stage=document.getElementById("stage"), cv=document.getElementById("cv"), ctx=cv.getContext("2d");
cv.width=WIDTH; cv.height=HEIGHT; cv.style.width=W+"px"; cv.style.height=H+"px";
stage.style.width=W+"px"; stage.style.height=H+"px";
// The entry is one pixel per grain square, drawn GRAIN device pixels wide.
const off=document.createElement("canvas"); off.width=ECOLS; off.height=EROWS;
const octx=off.getContext("2d"), img=octx.createImageData(ECOLS,EROWS), px=new Uint32Array(img.data.buffer);
let entryKey="";
let fit=false;
function layout(){ const s=fit?Math.min(1,innerWidth/W,innerHeight/H):1; stage.style.transform="translate(-50%,-50%) scale("+s+")"; }
addEventListener("resize",layout); layout();
document.getElementById("info").textContent="seeds = "+SEEDLIST+"\ndisplay = "+WIDTH+" x "+HEIGHT+" device pixels\n"+
  PARAMS.map(p=>p[0]+" = "+p[1]).join("\n")+"\n\n"+CMD;
function drawEntry(f){
  const S=seedNow(), key=f+","+sIdx+","+eIdx;
  if(key!==entryKey){
    shadeInto(px,S.A,S.P,ECOLS,f,S.looks[eIdx]);
    octx.putImageData(img,0,0); entryKey=key;
  }
  ctx.imageSmoothingEnabled=false;
  ctx.drawImage(off,0,0,ECOLS*GRAIN,EROWS*GRAIN);
}
function drawScene(sf){
  const v=VARS[cur], n=Math.min(sf,v.nf-1);
  ctx.font=v.gpx+"px Plex, monospace"; ctx.textAlign="center"; ctx.textBaseline="middle";
  for(let m=v.starts[n];m<v.starts[n+1];m++){
    const i=v.marks[4*m]|v.marks[4*m+1]<<8, g=v.marks[4*m+3];
    ctx.fillStyle="rgb("+g+","+g+","+g+")";
    ctx.fillText(v.glyphs[v.marks[4*m+2]],(i%v.cols+0.5)*v.cell,(Math.floor(i/v.cols)+0.5)*v.cell);
  }
}
function draw(f){
  ctx.clearRect(0,0,WIDTH,HEIGHT);
  if(f<endF()) drawEntry(f);
  else { ctx.fillStyle="#000"; ctx.fillRect(0,0,WIDTH,HEIGHT); drawScene(f-endF()); }
}
let speed=1, paused=false, pos=0, last=null, hold=0;
const total=()=>endF()+VARS[cur].nf;
const tm=document.getElementById("tm");
function tick(now){
  if(last!==null && !paused){
    const dt=(now-last)/1000;
    if(hold>0){ hold-=dt; if(hold<=0){pos=0;hold=0;} }
    else { pos+=dt*speed; if(Math.floor(pos*FPS)>=total()-1){ pos=(total()-1)/FPS; hold=2; } }
  }
  last=now;
  const f=Math.min(total()-1,Math.floor(pos*FPS+1e-9));
  draw(f);
  tm.textContent=(f<endF()?"entry ":"scene ")+((f<endF()?f:f-endF())/FPS).toFixed(1)+" s";
  requestAnimationFrame(tick);
}
function replay(){ pos=0; hold=0; paused=false; label(); }
function label(){ document.getElementById("bPause").textContent=(paused?"Play":"Pause")+" (Space)"; }
function setSpeed(s){ speed=s; document.querySelectorAll("[data-sp]").forEach(b=>b.classList.toggle("on",+b.dataset.sp===s)); }
function setFit(){ fit=!fit; document.getElementById("bFit").classList.toggle("on",fit); layout(); }
function setDesk(d){ stage.classList.toggle("dark",d); const b=document.getElementById("bDesk"); b.textContent="Desktop: "+(d?"dark":"light")+" (D)"; b.classList.toggle("on",d); }
function toggleDesk(){ setDesk(!stage.classList.contains("dark")); }
function togglePause(){ paused=!paused; label(); }
// Choosing a scene variant jumps to the start of the scene: the entry is the same for all of them.
function setVariant(i){
  cur=i; pos=endF()/FPS; hold=0;
  document.querySelectorAll("[data-v]").forEach(b=>b.classList.toggle("on",+b.dataset.v===i));
  document.getElementById("vn").textContent=VARS[i].name;
  document.getElementById("vq").textContent=VARS[i].question;
}
function setEntry(i){
  eIdx=i; replay(); showEntry();
}
function setSeed(k){
  sIdx=k; replay(); showEntry();
}
function showEntry(){
  const E=EVARS[eIdx];
  document.querySelectorAll("[data-e]").forEach(b=>b.classList.toggle("on",+b.dataset.e===eIdx));
  document.getElementById("en").textContent=E.name;
  document.getElementById("vq0").textContent=E.question;
  document.getElementById("lab").textContent="entry "+E.name+" · seed "+SEEDS[sIdx].seed+" · "+SEEDS[sIdx].drawn[eIdx];
}
const nextSeed=()=>setSeed((sIdx+1)%SEEDS.length);
EVARS.forEach((v,i)=>{
  const b=document.createElement("button"); b.dataset.e=i; b.textContent=v.name+" ("+(i+1)+")";
  b.onclick=()=>setEntry(i); document.getElementById("eb").appendChild(b);
});
VARS.forEach((v,i)=>{
  const b=document.createElement("button"); b.dataset.v=i; b.textContent=v.name+" (⇧"+(i+1)+")";
  b.onclick=()=>setVariant(i); document.getElementById("vb").appendChild(b);
});
document.getElementById("bSeed").onclick=nextSeed;
document.getElementById("bDesk").onclick=toggleDesk;
document.getElementById("bReplay").onclick=replay;
document.getElementById("bPause").onclick=togglePause;
document.getElementById("bFit").onclick=setFit;
document.querySelectorAll("[data-sp]").forEach(b=>b.onclick=()=>setSpeed(+b.dataset.sp));
addEventListener("keydown",e=>{
  if(e.ctrlKey||e.metaKey||e.altKey)return;
  // Digits and letters by e.code, so that any keyboard layout works.
  const dm=/^(?:Digit|Numpad)([1-9])$/.exec(e.code);
  if(dm){
    const n=+dm[1]-1;
    if(e.shiftKey){ if(n<VARS.length)setVariant(n); } else if(n<EVARS.length)setEntry(n);
    return;
  }
  if(e.code==="KeyR")replay(); else if(e.code==="Space"){e.preventDefault();togglePause();}
  else if(e.code==="KeyN")nextSeed();
  else if(e.code==="KeyF")setFit();
  else if(e.code==="KeyD")toggleDesk();
  else if(e.code==="KeyH"){
    for(const id of ["ui","lab"]){const u=document.getElementById(id);u.style.display=u.style.display==="none"?"":"none";}
  }
  else if(e.key==="[")setSpeed(0.5); else if(e.key==="\\")setSpeed(1); else if(e.key==="]")setSpeed(2);
});
// #v=NAME starts on that scene variant, #e=NAME on that entry variant, #s=K on that seed index,
// #d=dark on the dark stand-in desktop, #t=SECONDS starts the play there, to look at one moment again.
const hv=/[#&]v=([a-z0-9-]+)/.exec(location.hash), he=/[#&]e=([a-z0-9-]+)/.exec(location.hash), hs=/[#&]s=(\d+)/.exec(location.hash);
if(hs)sIdx=Math.min(+hs[1],SEEDS.length-1);
eIdx=Math.max(0,EVARS.findIndex(v=>he&&v.name===he[1]));
showEntry();
setVariant(Math.max(0,VARS.findIndex(v=>hv&&v.name===hv[1])));
if(/[#&]d=dark/.test(location.hash))setDesk(true);
const at=/[#&]t=([\d.]+)/.exec(location.hash); if(at)pos=Math.min(+at[1],(total()-1)/FPS);
let started=false;
function start(){ if(started)return; started=true; requestAnimationFrame(tick); }
setTimeout(start,1000);
(document.fonts&&document.fonts.load?document.fonts.load("13px Plex"):Promise.resolve()).then(start,start);
</script>
</body></html>
"##;
