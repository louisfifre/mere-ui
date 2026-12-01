//! What the page-writing programs share: the font, the text encodings, the entry written once for a page
//! (a WebGL2 shader that computes every grain from a seed's spread, the settings and the clock), and the scene's marks.
//! Each program uses a part of it, so unused items are not a fault here.
#![allow(dead_code)]

use screensaver::params::ENTRY_SETTINGS;
use screensaver::variants::ENTRY_VARIANTS;
use screensaver::{Frame, Params, Saver, Spread};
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
/// grain size and roughness. `map` is the coarse map, base64 of little-endian u16; `side`, `starts` and
/// `seconds` (the drawn time) are also shown in the page's corner.
pub fn spread_js(s: &Spread) -> String {
    let map: Vec<u8> = s.map.iter().flat_map(|v| v.to_le_bytes()).collect();
    format!(
        "{{side:\"{:?}\",starts:{},seconds:{},cols:{},rows:{},px:{},dpx:{},ds:{},ss:{},dseed:{},sseed:{},map:\"{}\"}}",
        s.side,
        s.drawn.starts,
        s.drawn.seconds,
        s.cols,
        s.rows,
        s.px,
        s.detail_px,
        s.detail_seconds,
        s.speckle_seconds,
        s.detail_seed,
        s.speckle_seed,
        base64(&map)
    )
}

/// The settings a page shows as sliders, as a JS array: name, range, step, and the value of `p` as default.
pub fn settings_js(p: &Params) -> String {
    let values = p.entries();
    let rows: Vec<String> = ENTRY_SETTINGS
        .iter()
        .map(|s| {
            let def = values.iter().find(|(n, _)| *n == s.name).map(|(_, v)| *v).expect("a setting is a parameter");
            format!("{{name:{},min:{},max:{},step:{},def:{def}}}", js_str(s.name), s.min, s.max, s.step)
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

/// The entry for a page, in JS: `decodeSpread(S)` turns a `spread_js` object's map into a Uint16Array,
/// `entryEnd(S, s)` is when every grain is black at settings `s` (an object by setting name), and
/// `EntryGL(canvas)` gives a renderer, or null without WebGL2. Its `draw(t, s, v)` paints the entry at `t`
/// seconds into the whole canvas; `v.origin` is the display pixel at the canvas's top-left, `v.width` and
/// `v.height` the display's size, `v.scale` the display pixels per canvas pixel (1 shows the grains exactly),
/// `v.avg` shows the mean of the 16 dither spots, what the eye reads from afar, and `v.raw` writes the
/// opacity and the grey as the red and green bytes for a check against the core.
///
/// The fragment shader is `Spread::arrival` and `Look::shade` written again, step by step in the same order,
/// with the same 32-bit hash; the preview's test runs it in a browser against the core.
pub const ENTRY_JS: &str = r#"function decodeSpread(S){ const b=b64(S.map); S.map=new Uint16Array(b.buffer,0,S.cols*S.rows); return S; }
function entryEnd(S,s){ return S.seconds+Math.max(0.05,s.entry_curve_seconds)+0.001; }
const ENTRY_VS=`#version 300 es
void main(){ vec2 p=vec2(float((gl_VertexID<<1)&2),float(gl_VertexID&2)); gl_Position=vec4(p*2.0-1.0,0.0,1.0); }`;
const ENTRY_FS=`#version 300 es
precision highp float; precision highp int; precision highp usampler2D;
uniform usampler2D uMap; uniform uvec2 uCoarse; uniform float uPx, uDpx, uDs, uSs, uDrawn; uniform uint uDseed, uSseed;
uniform uint uGrain; uniform float uRough, uT, uCurve, uBend, uSteps, uGrey;
uniform vec2 uOrigin; uniform vec2 uDisplay; uniform float uScale, uCanvasH; uniform bool uAvg, uRaw;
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
float m(uint c,uint r){ return float(texelFetch(uMap,ivec2(int(c),int(r)),0).r)/65535.0; }
float arrival(uint gx,uint gy){
  float half_=float(uGrain)/2.0;
  float x=float(gx*uGrain)+half_, y=float(gy*uGrain)+half_;
  float ux=clamp(x/uPx-0.5,0.0,float(uCoarse.x-1u)), uy=clamp(y/uPx-0.5,0.0,float(uCoarse.y-1u));
  uint c0=uint(floor(ux)), r0=uint(floor(uy)); uint c1=min(c0+1u,uCoarse.x-1u), r1=min(r0+1u,uCoarse.y-1u);
  float fx=ux-float(c0), fy=uy-float(r0);
  float top=m(c0,r0)+(m(c1,r0)-m(c0,r0))*fx, bottom=m(c0,r1)+(m(c1,r1)-m(c0,r1))*fx;
  float c=top+(bottom-top)*fy;
  float detail=noise32(uDseed,x/uDpx,y/uDpx), speckle=unit32(hash32(uSseed,gx,gy));
  float span=max(uDrawn-uRough*(uDs+uSs),0.5*uDrawn);
  float t=c*span+uRough*(detail*uDs+speckle*uSs);
  return min(t,uDrawn);
}
float opacity(float since){
  if(since<=0.0) return 0.0;
  float x=since/uCurve; if(x>=1.0) return 1.0;
  float u=1.0-pow(x,uBend); return 1.0-u*u;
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
  float a=opacity(uT-arrival(gx,gy));
  vec2 s;
  if(uAvg){
    float al=0.0, pg=0.0;
    for(int k=0;k<16;k++){ vec2 v=shade(a,(BAYER[k]+0.5)/16.0); al+=v.x; pg+=v.x*v.y; }
    o=vec4(vec3(pg/(16.0*255.0*255.0)),al/(16.0*255.0)); return;
  }
  s=shade(a,(BAYER[(gy&3u)*4u+(gx&3u)]+0.5)/16.0);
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
  const U={}; for(const n of ["uMap","uCoarse","uPx","uDpx","uDs","uSs","uDrawn","uDseed","uSseed","uGrain","uRough","uT","uCurve","uBend","uSteps","uGrey","uOrigin","uDisplay","uScale","uCanvasH","uAvg","uRaw"]) U[n]=gl.getUniformLocation(prog,n);
  const tex=gl.createTexture(); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D,tex);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.NEAREST);
  gl.uniform1i(U.uMap,0);
  let cur=null;
  return {
    gl,
    setSpread(S){
      if(cur===S) return; cur=S;
      gl.pixelStorei(gl.UNPACK_ALIGNMENT,1);
      gl.texImage2D(gl.TEXTURE_2D,0,gl.R16UI,S.cols,S.rows,0,gl.RED_INTEGER,gl.UNSIGNED_SHORT,S.map);
      gl.uniform2ui(U.uCoarse,S.cols,S.rows); gl.uniform1f(U.uPx,S.px); gl.uniform1f(U.uDpx,S.dpx);
      gl.uniform1f(U.uDs,S.ds); gl.uniform1f(U.uSs,S.ss); gl.uniform1f(U.uDrawn,S.seconds);
      gl.uniform1ui(U.uDseed,S.dseed>>>0); gl.uniform1ui(U.uSseed,S.sseed>>>0);
    },
    draw(t,s,v){
      const bits=Math.min(8,Math.max(1,Math.round(s.entry_bits)));
      gl.uniform1ui(U.uGrain,Math.min(4,Math.max(1,Math.round(s.entry_grain_px))));
      gl.uniform1f(U.uRough,Math.min(2,Math.max(0,s.entry_roughness))); gl.uniform1f(U.uT,t);
      gl.uniform1f(U.uCurve,Math.max(0.05,s.entry_curve_seconds)); gl.uniform1f(U.uBend,Math.min(8,Math.max(1,s.entry_bend)));
      gl.uniform1f(U.uSteps,(1<<bits)-1); gl.uniform1f(U.uGrey,Math.min(255,Math.max(0,s.entry_passage_grey)));
      gl.uniform2f(U.uOrigin,v.origin[0],v.origin[1]); gl.uniform2f(U.uDisplay,v.width,v.height);
      gl.uniform1f(U.uScale,v.scale); gl.uniform1f(U.uCanvasH,canvas.height);
      gl.uniform1i(U.uAvg,v.avg?1:0); gl.uniform1i(U.uRaw,v.raw?1:0);
      gl.viewport(0,0,canvas.width,canvas.height); gl.clearColor(0,0,0,0); gl.clear(gl.COLOR_BUFFER_BIT);
      gl.drawArrays(gl.TRIANGLES,0,3);
    }
  };
}"#;

/// What the seed drew, in one short English line for a page's corner.
pub fn drawn_text(s: &Spread) -> String {
    let d = &s.drawn;
    format!("{:?} side, {} start{}, spread {:.1} s", s.side, d.starts, if d.starts > 1 { "s" } else { "" }, d.seconds)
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
