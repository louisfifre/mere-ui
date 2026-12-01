//! What the page-writing programs share: the font, the text encodings, the entry written once for a page
//! (a WebGL2 shader that computes every grain from a seed's spread, the settings and the clock), and the scene's marks.
//! Each program uses a part of it, so unused items are not a fault here.
#![allow(dead_code)]

use screensaver::params::{ENTRY_SETTINGS, Kind};
use screensaver::variants::ENTRY_VARIANTS;
use screensaver::{Frame, Params, Place, Saver, Spread, Style};
use std::fmt::Write as _;

/// IBM Plex Mono, Latin-1 subset; its licence comment stays in each page that embeds it.
pub const FONT: &[u8] = include_bytes!("../../../../../fonts/IBMPlexMono-Regular-Latin1.woff2");

pub fn base64(bytes: &[u8]) -> String {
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
pub fn js_str(s: &str) -> String {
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

/// One seed's spread as a JS object literal: what a page needs to compute every grain of the entry for any
/// setting but the style. `w` and `h` are the display's size; `starts` the `STARTS_MAX` starting points the seed
/// drew, in device pixels, and `places` their words; `lobes` the outline's four lobes (a cos phase, a sin
/// phase); `lseed`, `dseed` and `sseed` the hash seeds of the lumps, the bumps and the grains' own delays. `style`
/// is 0 organic, 1 circuit, 2 pressure. For the circuit and the pressure style, `map` is the coarse map, base64
/// of little-endian u16, whole or only the part `part` holds (first column, first row, columns, rows), for a page
/// that shows one crop of the screen; `oc` and `or` are where that part starts. The pressure style adds `band`
/// (the same squares, where the band of grain ends) and `profile` (65 floats: how far across the band the mean
/// square has gone at each sixty-fourth of the thresholds). The organic spread has no map: a page computes its way.
pub fn spread_js(s: &Spread, part: Option<(u32, u32, u32, u32)>) -> String {
    spread_js_with(s, part, None, None)
}

/// What a page that shows many crops keeps once: the maps' base64 (`M` in the page) and the spreads' own fields
/// (`H`, object literals), so that crops that share a part or a seed's spread hold it once.
#[derive(Default)]
pub struct Pools {
    pub maps: Vec<String>,
    pub heads: Vec<String>,
}

impl Pools {
    fn intern(list: &mut Vec<String>, text: String) -> usize {
        list.iter().position(|t| *t == text).unwrap_or_else(|| {
            list.push(text);
            list.len() - 1
        })
    }
}

/// `spread_js`, with the map given (`map`, a whole coarse map of the spread's size, for the circuit with its
/// pockets filled: the object then says `filled:1` (and nothing otherwise) and a page does not fill it again), and, when there are
/// `pools`, the maps and the spread's own fields kept in them: the object then names `M[k]` and `H[k]`, globals
/// the page defines as the pools, and `decodeSpread` takes the fields from `h`.
pub fn spread_js_with(s: &Spread, part: Option<(u32, u32, u32, u32)>, map: Option<&[u16]>, mut pools: Option<&mut Pools>) -> String {
    let (oc, or, mc, mr) = part.unwrap_or((0, 0, s.cols, s.rows));
    assert!(oc + mc <= s.cols && or + mr <= s.rows, "the part leaves the coarse map");
    let mut cut = |from: &[u16]| {
        let mut out = Vec::with_capacity(mc as usize * mr as usize * 2);
        for r in or..or + mr {
            for c in oc..oc + mc {
                out.extend(from[(r * s.cols + c) as usize].to_le_bytes());
            }
        }
        let text = base64(&out);
        match pools.as_deref_mut() {
            Some(pools) => format!("M[{}]", Pools::intern(&mut pools.maps, text)),
            None => format!("\"{text}\""),
        }
    };
    let pairs = |v: Vec<[f32; 2]>| v.iter().map(|[a, b]| format!("[{a:?},{b:?}]")).collect::<Vec<_>>().join(",");
    let style = match s.style {
        Style::Organic => 0,
        Style::Circuit => 1,
        Style::Pressure => 2,
    };
    let (map_text, band_text) = (cut(map.unwrap_or(&s.map)), if s.band.is_empty() { "\"\"".to_string() } else { cut(&s.band) });
    let profile = if s.style == Style::Pressure { s.profile.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>().join(",") } else { String::new() };
    let head = format!(
        "style:{style},w:{},h:{},starts:[{}],places:[{}],lobes:[{}],lseed:{},cols:{},rows:{},px:{},dpx:{:?},ds:{:?},ss:{:?},dseed:{},sseed:{},profile:[{profile}]",
        s.width,
        s.height,
        pairs(s.starts.iter().map(|st| st.point).collect()),
        s.starts.iter().map(|st| js_str(&place_text(st.place))).collect::<Vec<_>>().join(","),
        pairs(s.lobes.to_vec()),
        s.lump_seed,
        s.cols,
        s.rows,
        s.px,
        s.detail_px,
        s.detail_seconds,
        s.speckle_seconds,
        s.detail_seed,
        s.speckle_seed,
    );
    let head = match pools {
        Some(pools) => format!("h:H[{}]", Pools::intern(&mut pools.heads, format!("{{{head}}}"))),
        None => head,
    };
    format!("{{{head}{},oc:{oc},or:{or},mc:{mc},mr:{mr},map:{map_text},band:{band_text}}}", if map.is_some() { ",filled:1" } else { "" })
}

/// The blue-noise table for a page, as the JS declaration `ENTRY_JS` reads: `BLUE`, a `Uint16Array` of 4096 ranks,
/// 64 columns wide, row-major. A page puts it after `ENTRY_JS`, where `b64` is defined.
pub fn blue_js() -> String {
    let bytes: Vec<u8> = screensaver::blue::ranks().iter().flat_map(|r| r.to_le_bytes()).collect();
    format!("const BLUE=new Uint16Array(b64(\"{}\").buffer);", base64(&bytes))
}

/// The part of a spread's coarse map that the crop of the display from (`x`, `y`), `w` x `h` device pixels,
/// reads: the squares under it and one more on each side, for a grain that straddles a square's edge (and for the
/// pressure style's bilinear read). `spread_js` cuts the band map the same way. The organic spread has no map: no
/// part.
pub fn map_part(s: &Spread, x: u32, y: u32, w: u32, h: u32) -> (u32, u32, u32, u32) {
    if s.px == 0 {
        return (0, 0, 0, 0);
    }
    let c0 = (x / s.px).saturating_sub(1);
    let r0 = (y / s.px).saturating_sub(1);
    let c1 = ((x + w).div_ceil(s.px) + 1).min(s.cols);
    let r1 = ((y + h).div_ceil(s.px) + 1).min(s.rows);
    (c0, r0, c1 - c0, r1 - r0)
}

/// The settings a page shows, as a JS array in the order of `ENTRY_SETTINGS`: name, label, kind (`number` with
/// its range and step, or `curve`), the sentence shown beside the control, and the value of `p` as default (for a
/// curve, its four numbers x1, y1, x2, y2).
pub fn settings_js(p: &Params) -> String {
    let values = p.entries();
    let value = |f: &str| values.iter().find(|(n, _)| *n == f).map(|(_, v)| *v).expect("a setting is a parameter");
    let rows: Vec<String> = ENTRY_SETTINGS
        .iter()
        .map(|s| {
            let head = format!("name:{},label:{},sentence:{}", js_str(s.name), js_str(s.label), js_str(s.sentence));
            match s.kind {
                Kind::Number { min, max, step } => format!("{{{head},kind:\"number\",min:{min},max:{max},step:{step},def:{}}}", value(s.name)),
                Kind::Curve => {
                    let def: Vec<String> = s.fields().iter().map(|f| value(f).to_string()).collect();
                    format!("{{{head},kind:\"curve\",def:[{}]}}", def.join(","))
                }
            }
        })
        .collect();
    format!("[{}]", rows.join(","))
}

/// The entry variants as a JS array: name, question, and the settings each one sets.
pub fn presets_js() -> String {
    let rows: Vec<String> = ENTRY_VARIANTS
        .iter()
        .map(|v| {
            let sets: Vec<String> = v.sets.iter().map(|(n, x)| format!("{n}:{x}")).collect();
            format!("{{name:{},question:{},sets:{{{}}}}}", js_str(v.name), js_str(v.question), sets.join(","))
        })
        .collect();
    format!("[{}]", rows.join(","))
}

/// The entry for a page, in JS. `decodeSpread(S)` turns a `spread_js` object's map into a Uint16Array and its
/// numbers into single precision. `curveTable(x1, y1, x2, y2)` and `curveInverse(x1, y1, x2, y2)` are
/// `Curve::table` and `Curve::inverse_table`, each a `Float32Array` of 68: the 65 values of the table, then three
/// 1.0 that pad it to 17 vec4 for the shader. `mix32`, `hash32`, `unit32` and `noise32` are `rand`'s, and
/// `organicWay(S, k, x, y)` is `Spread::organic_way`. `entryPace(S, s)` is `Pace::new` and `Look::new` at settings
/// `s` (an object by `Params` field name, all of them: the lumps' size is not a setting a person moves) for the
/// spread `S`: grain, roughness, seconds, the spread curve's inverse table, the open starts and their openings,
/// the outline's wobble and lumps, the longest way, the darkening's time and table, the bits and the passage grey.
/// The pattern: `BLUE` (a page's own `blue_js()`, defined after this code) is the 64 x 64 blue-noise ranks; with
/// `entry_pattern` at 0.5 or more the threshold of a grain is its rank's, the moment the dither would have made it
/// black (`darken` times the inverse darkening curve read at one minus the threshold) is added to its arrival, and
/// the shade is a step from clear to black. `fillPockets(map, cols, rows, fill)` is `fill_pockets` of `entry.rs`
/// in integers; the renderer uses it on a circuit spread's whole map when `entry_circuit_fill` is above 0 (a
/// spread that says `filled` holds its map already filled, as the entry board's crops do). The pressure style
/// (`S.style` 2) reads two maps, `S.map` and `S.band`, and the 65 values of `S.profile`.
/// `entryEnd(S, s)` is when the page's clock has every grain black: the spread's time, the darkening's, and a
/// millisecond. `EntryGL(canvas)` gives a renderer, or null without WebGL2: `setSpread(S)` takes a spread (the
/// organic, the circuit or the pressure one; the page chooses by the style setting), and `draw(t, s, v)` paints the entry
/// at `t` seconds into the whole canvas; `v.origin` is the display pixel at the canvas's top-left, `v.width` and
/// `v.height` the display's size, `v.scale` the display pixels per canvas pixel (1 shows the grains exactly;
/// above 1 a canvas pixel shows one grain, not a mean), and `v.raw` writes the opacity and the grey as the red and
/// green bytes for a check against the core.
///
/// Every helper is the Rust code step by step, `Math.fround` after each arithmetic operation, so that the tables
/// and the numbers of a pace are the core's to the bit. The fragment shader is `Spread::arrival` and
/// `Look::shade` written again in the same order, with the same 32-bit hash: the organic way (the loop over the
/// open starts, the lobes as powers of a complex number, the lumps, divided by the longest way) or the circuit's
/// coarse map read square by square, then the spread table, the bumps, the span; then the opacity through the
/// darkening table, and the shade. Both tables are read as the HLSL dissolve reads its own: `t[i >> 2][i & 3]`.
/// The preview's test runs the page against the core in a browser.
pub const ENTRY_JS: &str = r#"const F=Math.fround;
function decodeSpread(S){
  if(S.h) Object.assign(S,S.h);
  const b=b64(S.map); S.map=new Uint16Array(b.buffer,0,S.mc*S.mr);
  const bb=b64(S.band); S.band=new Uint16Array(bb.buffer,0,bb.length>>1);
  const pr=new Float32Array(68).fill(1); S.profile.forEach((v,i)=>pr[i]=v); S.profile=pr;
  S.starts=S.starts.map(p=>[F(p[0]),F(p[1])]); S.lobes=S.lobes.map(p=>[F(p[0]),F(p[1])]);
  S.dpx=F(S.dpx); S.ds=F(S.ds); S.ss=F(S.ss); return S;
}
function curveAxis(s,p1,p2){
  const u=F(1-s), a=F(F(F(F(3*u)*u)*s)*p1), b=F(F(F(F(3*u)*s)*s)*p2);
  return F(F(a+b)+F(F(s*s)*s));
}
function curveSolve(target,p1,p2){
  let lo=0, hi=1;
  for(let i=0;i<32;i++){ const mid=F(F(lo+hi)*0.5); if(curveAxis(mid,p1,p2)<target) lo=mid; else hi=mid; }
  return F(F(lo+hi)*0.5);
}
function curveBuild(by1,by2,out1,out2){
  const t=new Float32Array(68).fill(1); t[0]=0;
  for(let i=1;i<64;i++){ const s=curveSolve(F(i/64),by1,by2); t[i]=Math.min(1,Math.max(t[i-1],curveAxis(s,out1,out2))); }
  return t;
}
const unitClamp=v=>Math.min(1,Math.max(0,F(v)));
function curveTable(x1,y1,x2,y2){ x1=unitClamp(x1); y1=unitClamp(y1); x2=unitClamp(x2); y2=unitClamp(y2); return curveBuild(x1,x2,y1,y2); }
function curveInverse(x1,y1,x2,y2){ x1=unitClamp(x1); y1=unitClamp(y1); x2=unitClamp(x2); y2=unitClamp(y2); return curveBuild(y1,y2,x1,x2); }
function mix32(x){ x^=x>>>16; x=Math.imul(x,0x7feb352d); x^=x>>>15; x=Math.imul(x,0x846ca68b); return (x^(x>>>16))>>>0; }
function hash32(s,x,y){ return mix32(s^mix32(x^mix32(y))); }
function unit32(h){ return (h>>>8)/16777216; }
function sstep(x){ const t=Math.min(1,Math.max(0,x)); return F(F(t*t)*F(3-F(2*t))); }
function noise32(seed,x,y){
  const fx=Math.floor(x), fy=Math.floor(y), x0=fx>>>0, y0=fy>>>0, tx=sstep(F(x-fx)), ty=sstep(F(y-fy));
  const c=(dx,dy)=>unit32(hash32(seed,(x0+dx)>>>0,(y0+dy)>>>0));
  const c00=c(0,0), c10=c(1,0), c01=c(0,1), c11=c(1,1);
  const top=F(c00+F(F(c10-c00)*tx)), bottom=F(c01+F(F(c11-c01)*tx));
  return F(top+F(F(bottom-top)*ty));
}
function organicWay(S,k,x,y){
  let best=Infinity;
  for(let i=0;i<k.starts;i++){
    const dx=F(x-S.starts[i][0]), dy=F(y-S.starts[i][1]), r=F(Math.sqrt(F(F(dx*dx)+F(dy*dy))));
    let w=0;
    if(r>0){
      const cx=F(dx/r), cy=F(dy/r); let zx=cx, zy=cy;
      for(const l of S.lobes){ w=F(w+F(F(zx*l[0])-F(zy*l[1]))); const nx=F(F(zx*cx)-F(zy*cy)); zy=F(F(zx*cy)+F(zy*cx)); zx=nx; }
    }
    best=Math.min(best,F(k.open[i]+F(r/F(1+F(k.wobble*w)))));
  }
  return Math.max(F(best+F(k.lump*F(noise32(S.lseed,F(x/k.lumpPx),F(y/k.lumpPx))-k.lumpZero))),0);
}
function longestWay(S,k){
  let m=organicWay(S,k,S.w,S.h);
  for(let x=0;x<S.w;x+=8) m=Math.max(m,organicWay(S,k,x,0),organicWay(S,k,x,S.h));
  for(let y=0;y<S.h;y+=8) m=Math.max(m,organicWay(S,k,0,y),organicWay(S,k,S.w,y));
  return Math.max(m,1);
}
function entryPace(S,s){
  const cl=(v,lo,hi)=>Math.min(hi,Math.max(lo,F(v))), count=v=>Math.max(1,Math.round(v));
  const wobble=cl(s.entry_wobble,0,1), lumpPx=Math.max(F(s.entry_lump_px),16), first=S.starts[0];
  const k={
    grain:Math.min(4,count(s.entry_grain_px)), roughness:cl(s.entry_roughness,0,2), seconds:Math.max(F(s.entry_seconds),F(0.1)),
    spread:curveInverse(s.entry_spread_curve_x1,s.entry_spread_curve_y1,s.entry_spread_curve_x2,s.entry_spread_curve_y2),
    starts:Math.min(4,count(s.entry_starts)), open:[0,0,0,0], wobble:F(F(0.4)*wobble), lumpPx, lump:F(F(0.25*wobble)*lumpPx),
    lumpZero:noise32(S.lseed,F(first[0]/lumpPx),F(first[1]/lumpPx)), longest:1,
    darken:Math.max(F(s.entry_darken_seconds),F(0.05)),
    darkenTable:curveTable(s.entry_darken_curve_x1,s.entry_darken_curve_y1,s.entry_darken_curve_x2,s.entry_darken_curve_y2),
    bits:Math.min(8,count(s.entry_bits)), grey:cl(s.entry_passage_grey,0,255),
    spaced:F(s.entry_pattern)>=0.5, fill:F(s.entry_circuit_fill),
    inverseDarken:curveInverse(s.entry_darken_curve_x1,s.entry_darken_curve_y1,s.entry_darken_curve_x2,s.entry_darken_curve_y2)
  };
  if(S.style===0){
    if(k.starts>1){
      const all=k.starts; k.starts=1; const alone=longestWay(S,k), gap=cl(s.entry_start_gap,0,1);
      for(let i=1;i<all;i++) k.open[i]=F(F(i*gap)*alone);
      k.starts=all;
    }
    k.longest=longestWay(S,k);
  }
  return k;
}
// fillPockets is `fill_pockets` of entry.rs in integers: the circuit's map with its pockets eaten from their rim.
function heapPush(h,k){ let i=h.length; h.push(k); while(i>0){ const p=(i-1)>>1; if(h[p]<=k) break; h[i]=h[p]; i=p; } h[i]=k; }
function heapPop(h){
  const top=h[0], last=h.pop(), n=h.length;
  if(n>0){ let i=0; for(;;){ let c=2*i+1; if(c>=n) break; if(c+1<n&&h[c+1]<h[c]) c++; if(h[c]>=last) break; h[i]=h[c]; i=c; } h[i]=last; }
  return top;
}
function fillPockets(map,cols,rows,fill){
  const n=cols*rows, M=4194304, close=new Uint16Array(n), near=(i,f)=>{
    const c=i%cols, r=(i-c)/cols;
    if(c>0) f(i-1); if(c+1<cols) f(i+1); if(r>0) f(i-cols); if(r+1<rows) f(i+cols);
  };
  // The widest way to a side: a max-heap (negated keys) seeded by the outer ring at its own map value.
  let heap=[];
  for(let i=0;i<n;i++){ const c=i%cols, r=(i-c)/cols; if(c===0||r===0||c+1===cols||r+1===rows){ close[i]=map[i]; heapPush(heap,-(map[i]*M+i)); } }
  while(heap.length){
    const k=-heapPop(heap), i=k%M, v=(k-i)/M;
    if(v<close[i]) continue;
    near(i,j=>{ const nv=Math.min(v,map[j]); if(nv>close[j]){ close[j]=nv; heapPush(heap,-(nv*M+j)); } });
  }
  const pocket=new Uint8Array(n); for(let i=0;i<n;i++) pocket[i]=close[i]<map[i]?1:0;
  const step=Math.max(1,Math.round(F(F(65535/(cols+rows))/F(fill))));
  const out=Float64Array.from(map); heap=[];
  for(let i=0;i<n;i++) heap.push(out[i]*M+i);
  heap.sort((a,b)=>a-b);
  while(heap.length){
    const k=heapPop(heap), i=k%M, ti=(k-i)/M;
    if(ti>out[i]) continue;
    near(i,j=>{ if(!pocket[j]) return; const nt=Math.max(ti+step,close[j]); if(nt<out[j]){ out[j]=nt; heapPush(heap,nt*M+j); } });
  }
  return Uint16Array.from(out,v=>Math.min(v,65535));
}
function entryEnd(S,s){ return Math.max(F(s.entry_seconds),F(0.1))+Math.max(F(s.entry_darken_seconds),F(0.05))+0.001; }
const ENTRY_VS=`#version 300 es
void main(){ vec2 p=vec2(float((gl_VertexID<<1)&2),float(gl_VertexID&2)); gl_Position=vec4(p*2.0-1.0,0.0,1.0); }`;
const ENTRY_FS=`#version 300 es
precision highp float; precision highp int; precision highp usampler2D;
uniform usampler2D uMap, uBand, uBlue; uniform uvec2 uCoarse, uOrig; uniform float uPx, uDpx, uDs, uSs;
uniform uint uDseed, uSseed, uLseed, uStyle, uGrain, uNStarts;
uniform vec2 uStarts[4]; uniform vec2 uLobes[4]; uniform float uOpen[4];
uniform float uWobble, uLumpPx, uLump, uLumpZero, uLongest, uDarkenSeconds;
uniform vec4 uSpread[17]; uniform vec4 uDarken[17]; uniform vec4 uInvDarken[17]; uniform vec4 uProfile[17]; uniform bool uSpaced;
uniform float uRough, uT, uSeconds, uSteps, uGrey;
uniform vec2 uOrigin; uniform vec2 uDisplay; uniform float uScale, uCanvasH; uniform bool uRaw;
out vec4 o;
const float BAYER[16]=float[16](0.,8.,2.,10.,12.,4.,14.,6.,3.,11.,1.,9.,15.,7.,13.,5.);
uint mix32(uint x){ x^=x>>16u; x*=0x7feb352du; x^=x>>15u; x*=0x846ca68bu; return x^(x>>16u); }
uint hash32(uint s,uint x,uint y){ return mix32(s^mix32(x^mix32(y))); }
float unit32(uint h){ return float(h>>8u)/16777216.0; }
float sstep(float x){ float t=clamp(x,0.0,1.0); return t*t*(3.0-2.0*t); }
float noise32(uint s,float x,float y){
  float fx=floor(x), fy=floor(y); uint x0=uint(fx), y0=uint(fy);
  float tx=sstep(x-fx), ty=sstep(y-fy);
  float c00=unit32(hash32(s,x0,y0)), c10=unit32(hash32(s,x0+1u,y0)), c01=unit32(hash32(s,x0,y0+1u)), c11=unit32(hash32(s,x0+1u,y0+1u));
  float top=c00+(c10-c00)*tx, bottom=c01+(c11-c01)*tx;
  return top+(bottom-top)*ty;
}
float readSpread(float u){
  float v=clamp(u,0.0,1.0)*64.0; int i=min(int(floor(v)),63); float f=v-float(i);
  float a=uSpread[i>>2][i&3], b=uSpread[(i+1)>>2][(i+1)&3];
  return a+(b-a)*f;
}
float readDarken(float u){
  float v=clamp(u,0.0,1.0)*64.0; int i=min(int(floor(v)),63); float f=v-float(i);
  float a=uDarken[i>>2][i&3], b=uDarken[(i+1)>>2][(i+1)&3];
  return a+(b-a)*f;
}
float readInvDarken(float u){
  float v=clamp(u,0.0,1.0)*64.0; int i=min(int(floor(v)),63); float f=v-float(i);
  float a=uInvDarken[i>>2][i&3], b=uInvDarken[(i+1)>>2][(i+1)&3];
  return a+(b-a)*f;
}
float readProfile(float u){
  float v=clamp(u,0.0,1.0)*64.0; int i=min(int(floor(v)),63); float f=v-float(i);
  float a=uProfile[i>>2][i&3], b=uProfile[(i+1)>>2][(i+1)&3];
  return a+(b-a)*f;
}
float m(uint c,uint r){ return float(texelFetch(uMap,ivec2(int(c-uOrig.x),int(r-uOrig.y)),0).r)/65535.0; }
float mb(uint c,uint r){ return float(texelFetch(uBand,ivec2(int(c-uOrig.x),int(r-uOrig.y)),0).r)/65535.0; }
// The grain's threshold: the blue-noise rank's when the pattern is spaced, else the 4 x 4 dither's.
float thr(uint gx,uint gy){
  if(uSpaced) return (float(texelFetch(uBlue,ivec2(int(gx&63u),int(gy&63u)),0).r)+0.5)/4096.0;
  return (BAYER[(gy&3u)*4u+(gx&3u)]+0.5)/16.0;
}
float organicWay(float x,float y){
  float best=3.0e38;
  for(uint k=0u;k<uNStarts;k++){
    float dx=x-uStarts[k].x, dy=y-uStarts[k].y;
    float r=sqrt(dx*dx+dy*dy);
    float w=0.0;
    if(r>0.0){
      float cx=dx/r, cy=dy/r, zx=cx, zy=cy;
      for(int j=0;j<4;j++){
        w+=zx*uLobes[j].x-zy*uLobes[j].y;
        float nx=zx*cx-zy*cy; zy=zx*cy+zy*cx; zx=nx;
      }
    }
    best=min(best,uOpen[k]+r/(1.0+uWobble*w));
  }
  return max(best+uLump*(noise32(uLseed,x/uLumpPx,y/uLumpPx)-uLumpZero),0.0);
}
float arrival(uint gx,uint gy){
  float half_=float(uGrain)/2.0;
  float x=float(gx*uGrain)+half_, y=float(gy*uGrain)+half_;
  float c, detail=0.0;
  if(uStyle==0u){
    c=organicWay(x,y)/uLongest;
  } else if(uStyle==2u){
    float bt=thr(gx,gy);
    float fx=clamp(x/uPx-0.5,0.0,float(uCoarse.x)-1.0), fy=clamp(y/uPx-0.5,0.0,float(uCoarse.y)-1.0);
    uint x0=uint(fx), y0=uint(fy), x1=min(x0+1u,uCoarse.x-1u), y1=min(y0+1u,uCoarse.y-1u);
    float tx=fx-float(x0), ty=fy-float(y0);
    float ms=(m(x0,y0)*(1.0-tx)+m(x1,y0)*tx)*(1.0-ty)+(m(x0,y1)*(1.0-tx)+m(x1,y1)*tx)*ty;
    float me=(mb(x0,y0)*(1.0-tx)+mb(x1,y0)*tx)*(1.0-ty)+(mb(x0,y1)*(1.0-tx)+mb(x1,y1)*tx)*ty;
    c=ms+(me-ms)*readProfile(bt);
  } else {
    c=m(min(uint(x/uPx),uCoarse.x-1u),min(uint(y/uPx),uCoarse.y-1u));
  }
  c=readSpread(c);
  if(uStyle==0u) detail=noise32(uDseed,x/uDpx,y/uDpx);
  float speckle=unit32(hash32(uSseed,gx,gy));
  float span=max(uSeconds-uRough*(uDs+uSs),0.5*uSeconds);
  float t=c*span+uRough*(detail*uDs+speckle*uSs);
  return min(t,uSeconds);
}
float opacity(float since){
  if(since<0.0) return 0.0;
  if(uSpaced) return 1.0;
  float x=since/uDarkenSeconds; if(x>=1.0) return 1.0;
  return readDarken(x);
}
vec2 shade(float a,float d){
  float q=min(floor(clamp(a,0.0,1.0)*uSteps+d)/uSteps,1.0);
  float g=uGrey*4.0*q*(1.0-q);
  return vec2(floor(q*255.0+0.5),floor(g+0.5));
}
void main(){
  float cx=floor(gl_FragCoord.x), cy=uCanvasH-1.0-floor(gl_FragCoord.y);
  vec2 dp=floor(uOrigin+(vec2(cx,cy)+0.5)*uScale);
  if(dp.x<0.0||dp.y<0.0||dp.x>=uDisplay.x||dp.y>=uDisplay.y){ o=vec4(0.0); return; }
  uint gx=uint(dp.x)/uGrain, gy=uint(dp.y)/uGrain;
  float d=thr(gx,gy), at=arrival(gx,gy);
  // Spaced: the moment the dither would have made the grain black is folded into its arrival, and it is a step.
  if(uSpaced) at=at+uDarkenSeconds*readInvDarken(1.0-d);
  vec2 s=shade(opacity(uT-at),d);
  if(uRaw){ o=vec4(s.x/255.0,s.y/255.0,0.0,1.0); return; }
  float al=s.x/255.0; o=vec4(vec3(s.y/255.0*al),al);
}`;
function EntryGL(canvas){
  const gl=canvas.getContext("webgl2",{alpha:true,premultipliedAlpha:true,antialias:false,preserveDrawingBuffer:true});
  if(!gl) return null;
  const sh=(type,src)=>{ const x=gl.createShader(type); gl.shaderSource(x,src); gl.compileShader(x);
    if(!gl.getShaderParameter(x,gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(x)); return x; };
  const prog=gl.createProgram(); gl.attachShader(prog,sh(gl.VERTEX_SHADER,ENTRY_VS)); gl.attachShader(prog,sh(gl.FRAGMENT_SHADER,ENTRY_FS));
  gl.linkProgram(prog); if(!gl.getProgramParameter(prog,gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog));
  gl.useProgram(prog);
  const U={}; for(const n of ["uMap","uBand","uBlue","uInvDarken","uProfile","uSpaced","uCoarse","uOrig","uPx","uDpx","uDs","uSs","uDseed","uSseed","uLseed","uStyle","uGrain","uNStarts","uStarts","uLobes","uOpen","uWobble","uLumpPx","uLump","uLumpZero","uLongest","uDarkenSeconds","uSpread","uDarken","uRough","uT","uSeconds","uSteps","uGrey","uOrigin","uDisplay","uScale","uCanvasH","uRaw"]) U[n]=gl.getUniformLocation(prog,n);
  // Three integer textures, read as they are: the coarse map (unit 0), the pressure band's end (unit 1) and the
  // blue-noise ranks (unit 2, 64 x 64, uploaded once from the page's BLUE).
  const mk=unit=>{ const t=gl.createTexture(); gl.activeTexture(gl.TEXTURE0+unit); gl.bindTexture(gl.TEXTURE_2D,t);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.NEAREST); return t; };
  const put=(unit,w,h,data)=>{ gl.activeTexture(gl.TEXTURE0+unit); gl.texImage2D(gl.TEXTURE_2D,0,gl.R16UI,w,h,0,gl.RED_INTEGER,gl.UNSIGNED_SHORT,data); };
  mk(0); mk(1); mk(2);
  gl.uniform1i(U.uMap,0); gl.uniform1i(U.uBand,1); gl.uniform1i(U.uBlue,2);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT,1);
  put(2,64,64,BLUE);
  let cur=null, paceKey="", pace=null, mapKey="";
  const KEYS=["entry_grain_px","entry_roughness","entry_seconds","entry_spread_curve_x1","entry_spread_curve_y1","entry_spread_curve_x2","entry_spread_curve_y2","entry_starts","entry_start_gap","entry_wobble","entry_lump_px","entry_darken_seconds","entry_darken_curve_x1","entry_darken_curve_y1","entry_darken_curve_x2","entry_darken_curve_y2","entry_bits","entry_passage_grey","entry_pattern","entry_circuit_fill"];
  return {
    gl,
    setSpread(S){
      if(cur===S) return; cur=S; paceKey="";
      // The organic spread has no map, and only the pressure spread a band: a 1 x 1 texture the shader never reads.
      const some=S.mc>0&&S.mr>0;
      put(0,some?S.mc:1,some?S.mr:1,some?S.map:new Uint16Array(1)); mapKey="";
      put(1,some&&S.band.length?S.mc:1,some&&S.band.length?S.mr:1,some&&S.band.length?S.band:new Uint16Array(1));
      gl.uniform4fv(U.uProfile,S.profile);
      gl.uniform2ui(U.uCoarse,Math.max(1,S.cols),Math.max(1,S.rows)); gl.uniform2ui(U.uOrig,S.oc,S.or); gl.uniform1f(U.uPx,Math.max(1,S.px)); gl.uniform1f(U.uDpx,S.dpx);
      gl.uniform1f(U.uDs,S.ds); gl.uniform1f(U.uSs,S.ss); gl.uniform1ui(U.uStyle,S.style);
      gl.uniform1ui(U.uDseed,S.dseed>>>0); gl.uniform1ui(U.uSseed,S.sseed>>>0); gl.uniform1ui(U.uLseed,S.lseed>>>0);
      gl.uniform2fv(U.uStarts,new Float32Array(S.starts.flat())); gl.uniform2fv(U.uLobes,new Float32Array(S.lobes.flat()));
    },
    draw(t,s,v){
      const key=KEYS.map(n=>s[n]).join();
      if(key!==paceKey){ pace=entryPace(cur,s); paceKey=key; }
      const k=pace;
      // The circuit with its pockets filled: the map computed here from the seed's whole map, again when the fill
      // changes (a spread whose map is already filled, or only a part, is drawn as it is).
      const fillNow=cur.style===1&&k.fill>0&&!cur.filled&&cur.mc===cur.cols&&cur.mr===cur.rows;
      const want=fillNow?"f"+k.fill:"plain";
      if(want!==mapKey){
        let map=cur.map;
        if(fillNow){ if(!cur.fills||cur.fills.key!==k.fill) cur.fills={key:k.fill,map:fillPockets(cur.map,cur.cols,cur.rows,k.fill)}; map=cur.fills.map; }
        put(0,cur.mc>0?cur.mc:1,cur.mr>0?cur.mr:1,cur.mc>0?map:new Uint16Array(1)); mapKey=want;
      }
      gl.uniform1i(U.uSpaced,k.spaced?1:0); gl.uniform4fv(U.uInvDarken,k.inverseDarken);
      gl.uniform1ui(U.uGrain,k.grain); gl.uniform1f(U.uRough,k.roughness); gl.uniform1f(U.uT,t); gl.uniform1f(U.uSeconds,k.seconds);
      gl.uniform4fv(U.uSpread,k.spread); gl.uniform4fv(U.uDarken,k.darkenTable); gl.uniform1f(U.uDarkenSeconds,k.darken);
      gl.uniform1ui(U.uNStarts,k.starts); gl.uniform1fv(U.uOpen,new Float32Array(k.open));
      gl.uniform1f(U.uWobble,k.wobble); gl.uniform1f(U.uLumpPx,k.lumpPx); gl.uniform1f(U.uLump,k.lump);
      gl.uniform1f(U.uLumpZero,k.lumpZero); gl.uniform1f(U.uLongest,k.longest);
      gl.uniform1f(U.uSteps,k.spaced?1:(1<<k.bits)-1); gl.uniform1f(U.uGrey,k.grey);
      gl.uniform2f(U.uOrigin,v.origin[0],v.origin[1]); gl.uniform2f(U.uDisplay,v.width,v.height);
      gl.uniform1f(U.uScale,v.scale); gl.uniform1f(U.uCanvasH,canvas.height);
      gl.uniform1i(U.uRaw,v.raw?1:0);
      gl.viewport(0,0,canvas.width,canvas.height); gl.clearColor(0,0,0,0); gl.clear(gl.COLOR_BUFFER_BIT);
      gl.drawArrays(gl.TRIANGLES,0,3);
    }
  };
}"#;

/// Where a seed's entry starts, in one short English line for a page's corner.
pub fn drawn_text(s: &Spread, starts: u32) -> String {
    let words: Vec<String> = s.starts.iter().take(starts as usize).map(|st| place_text(st.place)).collect();
    let style = match s.style {
        Style::Organic => "organic",
        Style::Circuit => "circuit",
        Style::Pressure => "pressure",
    };
    format!("{style} spread from {}", words.join(", then "))
}

/// A starting place in a few words.
pub fn place_text(place: Place) -> String {
    match place {
        Place::Side { side, centre } => format!("the {} side at {:.0} %", format!("{side:?}").to_lowercase(), centre * 100.0),
        Place::Corner { right, bottom } => format!("the {}-{} corner", if bottom { "bottom" } else { "top" }, if right { "right" } else { "left" }),
        Place::Inside { x, y } => format!("inside at {:.0} %, {:.0} %", x * 100.0, y * 100.0),
    }
}

/// How many frames lie between two scene times at `fps`.
pub fn scene_frame_count(from: f64, to: f64, fps: u32) -> usize {
    ((to - from) * fps as f64).round().max(0.0) as usize
}

/// The scene's frames from `from` to `to` (seconds after `entry_end()`) at `fps`, only the cells inside
/// `crop` (col, row, cols, rows). Returns the marks (u16 little-endian index inside the crop, glyph index, grey,
/// per mark), the u32 little-endian start of each frame in marks (one more than there are frames), and the glyphs.
pub fn scene_marks(saver: &Saver, from: f64, to: f64, fps: u32, crop: (u16, u16, u16, u16)) -> (Vec<u8>, Vec<u8>, String) {
    let (c0, r0, cw, ch) = crop;
    let (gc, gr) = saver.grid();
    assert!(c0 as u32 + cw as u32 <= gc as u32 && r0 as u32 + ch as u32 <= gr as u32, "the crop leaves the grid");
    assert!(cw as usize * ch as usize <= 65536, "a crop of {cw}x{ch} cells does not fit a u16 index");
    let mut frame = Frame::new(gc, gr);
    let (mut marks, mut starts, mut glyphs) = (Vec::new(), Vec::new(), Vec::<char>::new());
    let mut total = 0u32;
    for k in 0..scene_frame_count(from, to, fps) {
        saver.frame_into(saver.entry_end() + from + k as f64 / fps as f64, &mut frame);
        starts.extend(total.to_le_bytes());
        for r in r0..r0 + ch {
            for c in c0..c0 + cw {
                let cell = frame.at(c, r);
                if cell.glyph == ' ' {
                    continue;
                }
                let g = glyphs.iter().position(|&x| x == cell.glyph).unwrap_or_else(|| {
                    glyphs.push(cell.glyph);
                    glyphs.len() - 1
                });
                assert!(g < 256, "more than 256 glyphs");
                marks.extend(((r - r0) as u16 * cw + (c - c0)).to_le_bytes());
                marks.push(g as u8);
                marks.push(cell.grey);
                total += 1;
            }
        }
    }
    starts.extend(total.to_le_bytes());
    (marks, starts, glyphs.into_iter().collect())
}
