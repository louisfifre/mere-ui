//! Writes one self-contained HTML file that plays the core in a browser: a tool to look at it, not a product.
//! The entry is computed in the page by a WebGL2 shader from each seed's spread, one per entry variant
//! (`shared::ENTRY_JS`, checked against the core by this program's test), so every slider position shows exactly
//! what the core gives; the scene's variants are replayed from the marks the core computed.

mod shared;

use mere_log::{Level, observe};
use screensaver::variants::{ENTRY_VARIANTS, VARIANTS, Variant};
use screensaver::{Params, Saver, Spread};
use shared::{ENTRY_JS, FONT, base64, drawn_text, js_str, presets_js, scene_marks, settings_js, spread_js};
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
    // Each entry variant has its own spread, as a variant may set the spread's style; the person's `--set` over it.
    let preset_params = |v: &Variant| -> Result<Params, String> {
        let mut vp = v.params();
        for (n, x) in &a.sets {
            vp.set(n, *x)?;
        }
        Ok(vp)
    };
    let mut seed_js = Vec::new();
    for &seed in &seeds {
        let (mut drawn, mut spreads) = (Vec::new(), Vec::new());
        for v in &ENTRY_VARIANTS {
            let s = Spread::new(seed, &preset_params(v)?, a.width, a.height);
            drawn.push(js_str(&drawn_text(&s)));
            spreads.push(spread_js(&s, None));
        }
        seed_js.push(format!("{{seed:\"{seed}\",drawn:[{}],spreads:[{}]}}", drawn.join(","), spreads.join(",")));
    }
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

    let params_js: Vec<String> = p.entries().iter().map(|(n, v)| format!("[{},{}]", js_str(n), js_str(&v.to_string()))).collect();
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
    let html = TEMPLATE
        .replace("__FONT__", &base64(FONT))
        .replace("__ENTRY__", ENTRY_JS)
        .replace("__WIDTH__", &a.width.to_string())
        .replace("__HEIGHT__", &a.height.to_string())
        .replace("__FPS__", &FPS.to_string())
        .replace("__CMD__", &js_str(&cmd))
        .replace("__PARAMS__", &format!("[{}]", params_js.join(",")))
        .replace("__SETTINGS__", &settings_js(&p))
        .replace("__PRESETS__", &presets_js())
        .replace("__SEEDS__", &format!("[{}]", seed_js.join(",")))
        .replace("__VARS__", &format!("[{}]", vars.join(",")));
    let path = std::path::Path::new(&a.out);
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create the folder of the output: {e}"))?;
    }
    std::fs::write(path, &html).map_err(|e| format!("cannot write the output: {e}"))?;
    let full = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    observe!(
        Info,
        "{} seeds from {}, {} entry variants, {} scene variants, {total_marks} marks",
        seeds.len(),
        a.seed,
        ENTRY_VARIANTS.len(),
        VARIANTS.len()
    );
    observe!(Info, "solved the spreads in {prep_secs:.2} s");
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
#stage { position:absolute; overflow:hidden; transform-origin:0 0; }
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
#ui { position:fixed; top:0; right:0; z-index:5; width:340px; background:#101010; color:#8a8a8a; font:11px "Plex",monospace; padding:6px 8px; }
#ui button { font:11px "Plex",monospace; color:#9a9a9a; background:#181818; border:1px solid #2a2a2a; padding:2px 6px; margin:0 2px 3px 0; cursor:pointer; }
#ui button.on { color:#d0d0d0; border-color:#555; }
#ui details { margin-top:4px; max-height:50vh; overflow:auto; }
#ui pre { margin:4px 0; white-space:pre-wrap; word-break:break-all; user-select:all; }
.row { display:grid; grid-template-columns:92px 1fr 96px; gap:6px; align-items:center; margin:2px 0; }
.row input { width:100%; margin:0; accent-color:#9a9a9a; }
.row .v { color:#d0d0d0; }
.head { color:#d0d0d0; margin-top:6px; }
#note { color:#c8a050; margin:4px 0; }
#vq, #pq { margin:2px 0 4px; }
#lab { position:fixed; left:0; bottom:0; z-index:6; font:12px "Plex",monospace; color:#c8c8c8; background:rgba(10,10,10,.82); padding:4px 8px; pointer-events:none; white-space:pre; }
</style></head><body>
<div id="stage">
<div id="wall"></div>
<div class="win" id="w1"><div class="bar"></div><div class="ln"></div><div class="ln" style="width:60%"></div><div class="ln" style="width:75%"></div></div>
<div class="win" id="w2"><div class="bar"></div><div class="ln"></div><div class="ln" style="width:80%"></div><div class="ln" style="width:45%"></div><div class="ln" style="width:65%"></div></div>
<div id="task"><i></i><i></i><i></i><i></i><i></i></div>
<canvas id="cv"></canvas>
<canvas id="sc"></canvas>
</div>
<div id="ui">
<div><button id="bReplay">Replay (R)</button><button id="bPause">Pause (Space)</button><button id="bFit">Fit (F)</button> <span id="tm"></span></div>
<div><button data-sp="0.25">0.25x (-)</button><button data-sp="0.5">0.5x ([)</button><button data-sp="1" class="on">1x (\)</button><button data-sp="2">2x (])</button></div>
<div class="head">Entry</div>
<div id="pb"></div><div id="pq"></div>
<div id="sl"></div>
<div><button id="bSeed">New seed (N)</button><button id="bDesk">Desktop: light (D)</button></div>
<div id="note"></div>
<div class="head">Scene</div>
<div id="vb"></div><div id="vq"></div>
<details><summary>Parameters</summary><pre id="info"></pre></details>
</div>
<div id="lab"></div>
<script>
"use strict";
// WIDTH and HEIGHT are the display's size in device pixels; the stage is that size in CSS pixels at the display's own scale.
const WIDTH=__WIDTH__, HEIGHT=__HEIGHT__, FPS=__FPS__;
const CMD=__CMD__, PARAMS=__PARAMS__, SETTINGS=__SETTINGS__, PRESETS=__PRESETS__;
const VARS=__VARS__, SEEDS=__SEEDS__;
const b64=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
__ENTRY__
for(const S of SEEDS)S.spreads.forEach(decodeSpread);
for(const v of VARS){
  v.marks=b64(v.marks); const sb=b64(v.starts); v.glyphs=Array.from(v.glyphs);
  v.starts=new Uint32Array(sb.length/4);
  for(let i=0;i<v.starts.length;i++)v.starts[i]=(sb[4*i]|sb[4*i+1]<<8|sb[4*i+2]<<16|sb[4*i+3]<<24)>>>0;
  v.nf=v.starts.length-1;
}
const LABELS={entry_bits:"Levels",entry_grain_px:"Grain",entry_seconds_min:"Spread from",entry_seconds_max:"Spread to",entry_spread_power:"Speed-up",entry_reach_seconds:"Reach",entry_veil:"Faint start",entry_ramp_seconds_min:"Ramp from",entry_ramp_seconds_max:"Ramp to",entry_bend_min:"Bend from",entry_bend_max:"Bend to",entry_passage_grey:"Passage grey",entry_roughness:"Roughness"};
const SHORT={entry_bits:"bits",entry_grain_px:"grain",entry_seconds_min:"spread",entry_seconds_max:"to",entry_spread_power:"power",entry_reach_seconds:"reach",entry_veil:"faint",entry_ramp_seconds_min:"ramp",entry_ramp_seconds_max:"to",entry_bend_min:"bend",entry_bend_max:"to",entry_passage_grey:"grey",entry_roughness:"roughness"};
const SECONDS=new Set(["entry_seconds_min","entry_seconds_max","entry_reach_seconds","entry_ramp_seconds_min","entry_ramp_seconds_max"]);
function shown(n,x){
  if(n==="entry_bits") return x===1?"1 bit: desktop or black":x===8?"8 bits: smooth":x+" bits: "+((1<<x)-1)+" steps";
  if(n==="entry_grain_px") return x+" px";
  if(SECONDS.has(n)) return x.toFixed(2)+" s";
  if(n==="entry_spread_power") return x===1?"1: steady":x.toFixed(2)+": slow, then fast";
  return String(x);
}
// The settings in play: the sliders, and the first preset's style and spread, until another preset is chosen.
const set={}; for(const s of SETTINGS)set[s.name]=s.def;
Object.assign(set,PRESETS[0].sets);
let sIdx=0, cur=0, pIdx=-1, spIdx=0;
const stage=document.getElementById("stage"), cv=document.getElementById("cv"), sc=document.getElementById("sc"), sctx=sc.getContext("2d");
let R=null, glError="";
try{ R=EntryGL(cv); if(!R) glError="This page needs WebGL2, which this browser does not give: the entry cannot be shown."; }
catch(e){ glError="The entry's shader did not build: "+e.message; }
const spreadNow=()=>SEEDS[sIdx].spreads[spIdx];
const endT=()=>entryEnd(spreadNow(),set);
let fit=false, scale=1;
// The stage is placed on whole device pixels, so that one canvas pixel is one device pixel when it is not fitted.
function layout(){
  const dpr=window.devicePixelRatio||1, W=WIDTH/dpr, H=HEIGHT/dpr;
  for(const c of [cv,sc]){ c.width=WIDTH; c.height=HEIGHT; c.style.width=W+"px"; c.style.height=H+"px"; }
  stage.style.width=W+"px"; stage.style.height=H+"px";
  scale=fit?Math.min(1,innerWidth/W,innerHeight/H):1;
  const left=Math.round((innerWidth-W*scale)/2*dpr)/dpr, top=Math.round((innerHeight-H*scale)/2*dpr)/dpr;
  stage.style.transform="translate("+left+"px,"+top+"px) scale("+scale+")";
  const seen=[Math.min(WIDTH,Math.round(innerWidth*dpr)),Math.min(HEIGHT,Math.round(innerHeight*dpr))];
  let n=glError;
  if(!n && scale<1) n="Fit: the display is shown at "+Math.round(scale*100)+" %, so a grain is not shown at its size. Press F to see the grains exactly.";
  else if(!n && (seen[0]<WIDTH||seen[1]<HEIGHT)) n="The window shows "+seen[0]+" x "+seen[1]+" of the "+WIDTH+" x "+HEIGHT+" display, cut at its edges; the grains are exact.";
  document.getElementById("note").textContent=n;
  last=null;
}
addEventListener("resize",layout);
function drawScene(sf){
  const v=VARS[cur], n=Math.min(sf,v.nf-1);
  sctx.fillStyle="#000"; sctx.fillRect(0,0,WIDTH,HEIGHT);
  sctx.font=v.gpx+"px Plex, monospace"; sctx.textAlign="center"; sctx.textBaseline="middle";
  for(let m=v.starts[n];m<v.starts[n+1];m++){
    const i=v.marks[4*m]|v.marks[4*m+1]<<8, g=v.marks[4*m+3];
    sctx.fillStyle="rgb("+g+","+g+","+g+")";
    sctx.fillText(v.glyphs[v.marks[4*m+2]],(i%v.cols+0.5)*v.cell,(Math.floor(i/v.cols)+0.5)*v.cell);
  }
}
let inScene=null;
function draw(pos){
  const e=endT();
  if(pos<e){
    if(inScene!==false){ sctx.clearRect(0,0,WIDTH,HEIGHT); inScene=false; }
    if(R){ R.setSpread(spreadNow()); R.draw(pos,set,{origin:[0,0],width:WIDTH,height:HEIGHT,scale:1,raw:false}); }
  } else { inScene=true; drawScene(Math.floor((pos-e)*FPS)); }
}
let speed=1, paused=false, pos=0, last=null, hold=0;
const total=()=>endT()+(VARS[cur].nf-1)/FPS;
const tm=document.getElementById("tm");
function tick(now){
  if(last!==null && !paused){
    const dt=Math.min(0.1,(now-last)/1000);
    if(hold>0){ hold-=dt; if(hold<=0){pos=0;hold=0;} }
    else { pos+=dt*speed; if(pos>=total()){ pos=total(); hold=2; } }
  }
  last=now;
  draw(pos);
  const e=endT();
  tm.textContent=(pos<e?"entry "+pos.toFixed(1)+" of "+e.toFixed(1):"scene "+(pos-e).toFixed(1))+" s";
  requestAnimationFrame(tick);
}
function replay(){ pos=0; hold=0; paused=false; label(); }
function label(){ document.getElementById("bPause").textContent=(paused?"Play":"Pause")+" (Space)"; }
function setSpeed(s){ speed=s; document.querySelectorAll("[data-sp]").forEach(b=>b.classList.toggle("on",+b.dataset.sp===s)); }
function setFit(){ fit=!fit; document.getElementById("bFit").classList.toggle("on",fit); layout(); }
function setDesk(d){ stage.classList.toggle("dark",d); const b=document.getElementById("bDesk"); b.textContent="Desktop: "+(d?"dark":"light")+" (D)"; b.classList.toggle("on",d); showSettings(); }
function toggleDesk(){ setDesk(!stage.classList.contains("dark")); }
function togglePause(){ paused=!paused; label(); }
// Choosing a scene variant jumps to the start of the scene: the entry is the same for all of them.
function setVariant(i){
  cur=i; pos=endT(); hold=0;
  document.querySelectorAll("[data-v]").forEach(b=>b.classList.toggle("on",+b.dataset.v===i));
  document.getElementById("vq").textContent=VARS[i].name+": "+VARS[i].question;
}
// The preset whose every setting matches the sliders, or -1.
function matching(){ return PRESETS.findIndex(p=>Object.keys(p.sets).every(k=>set[k]===p.sets[k])); }
// A preset sets every slider, and its own spread for every seed, kept when a slider then moves.
function setPreset(i){ Object.assign(set,PRESETS[i].sets); spIdx=i; syncSliders(); replay(); }
function showSettings(){
  pIdx=matching();
  document.querySelectorAll("[data-p]").forEach(b=>b.classList.toggle("on",+b.dataset.p===pIdx));
  document.getElementById("pq").textContent=pIdx>=0?PRESETS[pIdx].name+": "+PRESETS[pIdx].question:"Own settings.";
  const S=SEEDS[sIdx], k=entryTiming(spreadNow(),set), line=SETTINGS.map(s=>SHORT[s.name]+" "+set[s.name]+(s.name==="entry_grain_px"?" px":SECONDS.has(s.name)?" s":"")).join(" · ");
  document.getElementById("lab").textContent=line+"\n"+(pIdx>=0?"preset "+PRESETS[pIdx].name:"own settings on the spread of "+PRESETS[spIdx].name)+" · seed "+S.seed+" · "+S.drawn[spIdx]+" · spread "+k.seconds.toFixed(1)+" s · desktop "+(stage.classList.contains("dark")?"dark":"light");
  const sets=SETTINGS.map(s=>"--set "+s.name+"="+set[s.name]).join(" ");
  document.getElementById("info").textContent="display = "+WIDTH+" x "+HEIGHT+" device pixels\nseeds = "+SEEDS.map(s=>s.seed).join(", ")+"\n\nsettings: "+sets+"\n\n"+
    PARAMS.filter(p=>!(p[0] in set)).map(p=>p[0]+" = "+p[1]).join("\n")+"\n\n"+CMD;
  try{ history.replaceState(null,"","#p="+spIdx+"&"+SETTINGS.map(s=>s.name+"="+set[s.name]).join("&")+"&s="+sIdx+(stage.classList.contains("dark")?"&d=dark":"")); }catch(e){}
}
function syncSliders(){
  for(const s of SETTINGS){ document.getElementById("in_"+s.name).value=set[s.name]; document.getElementById("v_"+s.name).textContent=shown(s.name,set[s.name]); }
  showSettings();
}
function setSeed(k){ sIdx=k; replay(); showSettings(); }
const nextSeed=()=>setSeed((sIdx+1)%SEEDS.length);
for(const s of SETTINGS){
  const row=document.createElement("label"); row.className="row";
  row.innerHTML='<span></span><input type="range"><span class="v"></span>';
  row.children[0].textContent=LABELS[s.name]||s.name; row.children[2].id="v_"+s.name;
  const inp=row.children[1]; inp.id="in_"+s.name; inp.min=s.min; inp.max=s.max; inp.step=s.step; inp.value=s.def;
  // A slider never keeps the keyboard, so that the page's keys always reach the page.
  inp.oninput=()=>{ set[s.name]=+inp.value; row.children[2].textContent=shown(s.name,set[s.name]); showSettings(); };
  inp.onchange=()=>inp.blur();
  document.getElementById("sl").appendChild(row);
}
PRESETS.forEach((p,i)=>{
  const b=document.createElement("button"); b.dataset.p=i; b.textContent=p.name+" ("+(i+1)+")";
  b.onclick=()=>setPreset(i); document.getElementById("pb").appendChild(b);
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
    if(e.shiftKey){ if(n<VARS.length)setVariant(n); } else if(n<PRESETS.length)setPreset(n);
    return;
  }
  if(e.code==="KeyR")replay(); else if(e.code==="Space"){e.preventDefault();togglePause();}
  else if(e.code==="KeyN")nextSeed();
  else if(e.code==="KeyF")setFit();
  else if(e.code==="KeyD")toggleDesk();
  else if(e.code==="KeyH"){
    for(const id of ["ui","lab"]){const u=document.getElementById(id);u.style.display=u.style.display==="none"?"":"none";}
  }
  else if(e.key==="-")setSpeed(0.25); else if(e.key==="[")setSpeed(0.5); else if(e.key==="\\")setSpeed(1); else if(e.key==="]")setSpeed(2);
});
// The address keeps the settings: #p=K the preset whose spread plays, #entry_bits=3&entry_grain_px=1&... sets
// those sliders, #s=K the seed index,
// #d=dark the dark stand-in desktop, #v=NAME the scene variant, #t=SECONDS starts the play there.
const H=location.hash;
const hp=/[#&]p=(\d+)/.exec(H); if(hp){ spIdx=Math.min(+hp[1],PRESETS.length-1); Object.assign(set,PRESETS[spIdx].sets); }
for(const s of SETTINGS){ const m=new RegExp("[#&]"+s.name+"=([\\d.]+)").exec(H); if(m)set[s.name]=Math.min(s.max,Math.max(s.min,+m[1])); }
const hs=/[#&]s=(\d+)/.exec(H); if(hs)sIdx=Math.min(+hs[1],SEEDS.length-1);
const hv=/[#&]v=([a-z0-9-]+)/.exec(H);
setVariant(Math.max(0,VARS.findIndex(v=>hv&&v.name===hv[1])));
pos=0;
layout();
if(/[#&]d=dark/.test(H))setDesk(true);
syncSliders();
const at=/[#&]t=([\d.]+)/.exec(H); if(at)pos=Math.min(+at[1],total());
let started=false;
function start(){ if(started)return; started=true; requestAnimationFrame(tick); }
setTimeout(start,1000);
(document.fonts&&document.fonts.load?document.fonts.load("13px Plex"):Promise.resolve()).then(start,start);
</script>
</body></html>
"##;

#[cfg(test)]
mod tests {
    use super::*;
    use screensaver::{Entry, Shade};

    /// The check page's display: small, so that the expected shades stay a few hundred kilobytes.
    const CHECK: (u32, u32) = (200, 120);

    /// The cases checked: an entry variant, then settings moved over it, so that every setting moves at least
    /// once, both styles and the faint start included, with a grain that does not divide the display.
    const CASES: [(&str, &[(&str, f32)]); 5] = [
        ("one-bit", &[]),
        ("wave", &[]),
        ("circuit", &[("entry_roughness", 1.0)]),
        ("one-bit", &[("entry_bits", 3.0), ("entry_grain_px", 3.0), ("entry_roughness", 2.0), ("entry_passage_grey", 48.0), ("entry_spread_power", 0.5)]),
        ("wave", &[("entry_bits", 8.0), ("entry_grain_px", 1.0), ("entry_reach_seconds", 5.0), ("entry_veil", 0.6), ("entry_ramp_seconds_min", 0.2), ("entry_ramp_seconds_max", 5.0), ("entry_bend_min", 1.0), ("entry_bend_max", 4.0), ("entry_seconds_min", 1.0), ("entry_seconds_max", 12.0), ("entry_roughness", 0.0)]),
    ];
    const TIMES: [f32; 4] = [0.0, 2.0, 4.5, 7.5];

    /// A page that draws every case at every time with the page's own shader, reads its pixels back and
    /// compares them with the core's shades, then writes what it found into the page.
    fn check_page(seed: u64) -> String {
        let (w, h) = CHECK;
        let mut cases = Vec::new();
        for &(name, sets) in &CASES {
            let mut p = screensaver::variants::entry_variant(name).unwrap().params();
            for &(n, v) in sets {
                p.set(n, v).unwrap();
            }
            let spread = Spread::new(seed, &p, w, h);
            let e = Entry::from_spread(spread.clone(), &p, w, h);
            let mut want = Vec::new();
            let mut out: Vec<Shade> = Vec::new();
            for &t in &TIMES {
                e.paint(t as f64, &mut out);
                for y in 0..h {
                    for x in 0..w {
                        let s = out[((y / e.grain) * e.cols + x / e.grain) as usize];
                        want.extend([s.alpha, s.grey]);
                    }
                }
            }
            let settings: Vec<String> = p.entries().iter().map(|(n, v)| format!("{n}:{v}")).collect();
            cases.push(format!("{{S:decodeSpread({}),s:{{{}}},want:\"{}\"}}", spread_js(&spread, None), settings.join(","), base64(&want)));
        }
        let times: Vec<String> = TIMES.iter().map(|t| t.to_string()).collect();
        format!(
            r#"<!doctype html><html><body><canvas id="c" width="{w}" height="{h}"></canvas><pre id="out">not run</pre><script>
const b64=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
{ENTRY_JS}
const CASES=[{}], TIMES=[{}];
const out=document.getElementById("out");
try{{
  const c=document.getElementById("c"), R=EntryGL(c);
  if(!R) throw new Error("no WebGL2");
  const px=new Uint8Array({w}*{h}*4); let n=0, bad=0, worst=0, first="";
  for(const C of CASES){{
    R.setSpread(C.S);
    const want=b64(C.want);
    TIMES.forEach((t,k)=>{{
      R.draw(t,C.s,{{origin:[0,0],width:{w},height:{h},scale:1,raw:true}});
      R.gl.readPixels(0,0,{w},{h},R.gl.RGBA,R.gl.UNSIGNED_BYTE,px);
      for(let y=0;y<{h};y++)for(let x=0;x<{w};x++){{
        const g=4*(({h}-1-y)*{w}+x), e=2*((k*{h}+y)*{w}+x);
        const da=Math.abs(px[g]-want[e]), dg=Math.abs(px[g+1]-want[e+1]);
        n++; if(da||dg){{ bad++; worst=Math.max(worst,da,dg); if(!first)first="t="+t+" x="+x+" y="+y+" got "+px[g]+","+px[g+1]+" want "+want[e]+","+want[e+1]; }}
      }}
    }});
  }}
  out.textContent="RESULT "+JSON.stringify({{n,bad,worst,first}});
}}catch(e){{ out.textContent="ERROR "+e.message; }}
</script></body></html>"#,
            cases.join(","),
            times.join(",")
        )
    }

    /// Runs the page's shader in a browser, against the core, when `SCREENSAVER_BROWSER` names a Chromium
    /// browser (Edge or Chrome) that can run headless; skipped without it, as no browser is part of the build.
    #[test]
    fn the_page_shader_follows_the_core() {
        let Ok(browser) = std::env::var("SCREENSAVER_BROWSER") else {
            println!("skipped: SCREENSAVER_BROWSER does not name a browser");
            return;
        };
        let dir = std::env::temp_dir().join(format!("screensaver-check-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let page = dir.join("check.html");
        std::fs::write(&page, check_page(11)).unwrap();
        let url = format!("file:///{}", page.display().to_string().replace('\\', "/"));
        let run = std::process::Command::new(&browser)
            .args([
                "--headless=new",
                "--use-angle=swiftshader",
                "--enable-unsafe-swiftshader",
                "--no-first-run",
                "--disable-extensions",
                &format!("--user-data-dir={}", dir.join("profile").display()),
                "--virtual-time-budget=20000",
                "--dump-dom",
                &url,
            ])
            .output()
            .expect("the browser runs");
        let dom = String::from_utf8_lossy(&run.stdout).to_string();
        let _ = std::fs::remove_dir_all(&dir);
        let line = dom.lines().find(|l| l.contains("RESULT") || l.contains("ERROR")).unwrap_or("").to_string();
        println!("{line}");
        assert!(line.contains("RESULT"), "the check did not run: {line:?} {}", String::from_utf8_lossy(&run.stderr));
        let field = |k: &str| -> u64 {
            let i = line.find(&format!("\"{k}\":")).unwrap() + k.len() + 3;
            line[i..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap()
        };
        let (n, bad) = (field("n"), field("bad"));
        assert!(n == (CASES.len() * TIMES.len()) as u64 * (CHECK.0 * CHECK.1) as u64, "{n} pixels compared");
        // The GPU's pow and the page's single-precision clock can put a grain on the other side of a dither
        // threshold for one frame: that is allowed for one pixel in a thousand, nothing more.
        assert!(bad * 1000 <= n, "{bad} of {n} pixels differ from the core");
    }
}
