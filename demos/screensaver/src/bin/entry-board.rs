//! Writes the entry board: one small self-contained HTML page for a phone, where each preset of the entry plays in
//! a loop, reduced on a light and a dark stand-in desktop, and on a strip at the screen's real grain. Like the
//! preview it computes the entry in the page (a WebGL2 shader) from the seeds' spreads and holds no copy of the
//! core's logic. All its text is French, kept in `TEXT_FR`.

mod shared;

use mere_log::{Level, observe};
use screensaver::variants::ENTRY_VARIANTS;
use screensaver::{Params, Spread};
use shared::{ENTRY_JS, FONT, base64, settings_js, spread_js};
use std::time::Instant;

/// French text by English key. The page shows nothing that is not here, apart from numbers and the drawn line.
const TEXT_FR: &[(&str, &str)] = &[
    ("title", "Écran de veille : planche de l'entrée"),
    ("intro", "Chaque préréglage de l'entrée joue en boucle sur un faux bureau clair et sur un faux bureau sombre : d'abord l'écran entier, réduit, puis une bande au grain réel de l'écran. Le bouton change la graine, qui change le côté, le nombre de départs et la durée de l'étalement."),
    ("seed", "graine"),
    ("next_seed", "graine suivante"),
    ("light", "bureau clair"),
    ("dark", "bureau sombre"),
    ("reduced", "Image réduite : chaque point montre la moyenne d'un bloc de 4 × 4 grains, ce que l'œil lit de loin."),
    ("strip", "La bande montre un morceau de l'écran, le milieu, à son grain réel : un pixel du canevas pour un pixel de l'appareil."),
    ("inexact", "Le rapport de pixels de cet appareil n'est pas un nombre entier : la bande est proche du grain réel, pas exacte."),
    ("no_webgl", "Ce navigateur ne donne pas WebGL2 : rien ne peut être montré."),
    ("settings", "réglages :"),
    ("Top", "côté haut"),
    ("Bottom", "côté bas"),
    ("Left", "côté gauche"),
    ("Right", "côté droit"),
    ("start", "départ"),
    ("starts", "départs"),
    ("spread", "étalement"),
    ("one-bit", "Chaque grain est le bureau ou noir, et seule la densité des grains noirs grandit le long de la courbe : la base qui marche sur n'importe quel écran ?"),
    ("few-bits", "Trois bits, sept paliers de noir entre le bureau et le noir, répartis par la trame : une texture plus fine qui se lit encore comme des grains ?"),
    ("smooth", "Huit bits, toutes les opacités qu'un octet peut tenir : la même courbe, sans aucune texture ?"),
    ("smooth-grey", "Lisse, en passant par un gris de 48 à mi-opacité : de la matière sur un bureau clair, un peu de lumière sur un bureau sombre ?"),
];

/// A page this big or bigger is refused: the conversation that shows it has a limit.
const MAX_BYTES: usize = 450 * 1024;
const SCREEN: (u32, u32) = (3840, 2160);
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

/// A number the French way: a decimal comma, no trailing zeros.
fn num(x: f32) -> String {
    let s = format!("{:.2}", x);
    s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

/// What a seed drew, in French: its side, its starting places and the time of its spread.
fn drawn_fr(s: &Spread) -> Result<String, String> {
    let d = &s.drawn;
    let starts = fr(if d.starts > 1 { "starts" } else { "start" })?;
    Ok(format!("{}, {} {starts}, {} {} s", fr(&format!("{:?}", s.side))?, d.starts, fr("spread")?, num(d.seconds)))
}

/// The line of settings a preset plays at, from its parameters.
fn settings_line(p: &Params) -> String {
    let all = p.entries();
    let get = |n: &str| all.iter().find(|(k, _)| *k == n).map(|(_, v)| *v).unwrap_or(0.0);
    format!(
        "bits {} · grain {} px · courbe {} s · courbure {} · gris {} · rugosité {}",
        num(get("entry_bits")),
        num(get("entry_grain_px")),
        num(get("entry_curve_seconds")),
        num(get("entry_bend")),
        num(get("entry_passage_grey")),
        num(get("entry_roughness"))
    )
}

const DESK: &str = r#"<div class="desk __K__"><div class="w w1"><i></i><b></b><b style="width:60%"></b><b style="width:75%"></b></div><div class="w w2"><i></i><b></b><b style="width:80%"></b><b style="width:45%"></b></div><div class="task"><u></u><u></u><u></u><u></u><u></u></div><canvas data-kind="__V__"></canvas></div>"#;

fn desk(kind: &str, view: &str) -> String {
    DESK.replace("__K__", kind).replace("__V__", view)
}

fn run(a: &Args) -> Result<(), String> {
    for v in &ENTRY_VARIANTS {
        fr(v.name)?;
    }
    let seeds = [a.seed, a.seed + 1, a.seed + 2];
    let defaults = Params::default();
    let spreads: Vec<Spread> = seeds.iter().map(|&s| Spread::new(s, &defaults, SCREEN.0, SCREEN.1)).collect();
    let spread_list: Vec<String> = spreads.iter().map(spread_js).collect();
    let seed_word = fr("seed")?;
    let mut drawn = Vec::new();
    for (s, n) in spreads.iter().zip(&seeds) {
        drawn.push(format!("\"{}\"", html(&format!("{seed_word} {n} · {}", drawn_fr(s)?))));
    }

    let (light, dark) = (html(fr("light")?), html(fr("dark")?));
    let (reduced, strip, inexact) = (html(fr("reduced")?), html(fr("strip")?), html(fr("inexact")?));
    let (no_webgl, settings_label) = (html(fr("no_webgl")?), html(fr("settings")?));
    let mut boxes = String::new();
    let mut presets = Vec::new();
    for v in &ENTRY_VARIANTS {
        let sets: Vec<String> = v.sets.iter().map(|(n, x)| format!("{n}:{x}")).collect();
        presets.push(format!("{{{}}}", sets.join(",")));
        boxes.push_str(&format!(
            "<section class=\"box\" data-p=\"{i}\"><div class=\"t\"><div class=\"name\">{name}</div><p>{q}</p><p class=\"small\">{settings_label} {line}</p></div>\n<p class=\"nogl\" hidden>{no_webgl}</p>\n<div class=\"views\">\n<div class=\"cell r\">{d1}</div><div class=\"cap small\">{reduced} ({light})</div>\n<div class=\"cell r\">{d2}</div><div class=\"cap small\">{reduced} ({dark})</div>\n<div class=\"cell s\">{d3}</div><div class=\"cap small\">{strip} ({light})<span class=\"inexact\" hidden> {inexact}</span></div>\n<div class=\"cell s\">{d4}</div><div class=\"cap small\">{dark}</div>\n</div></section>\n",
            i = presets.len() - 1,
            name = html(v.name),
            q = html(fr(v.name)?),
            line = html(&settings_line(&v.params())),
            d1 = desk("light", "reduced"),
            d2 = desk("dark", "reduced"),
            d3 = desk("light", "strip"),
            d4 = desk("dark", "strip"),
        ));
    }

    let cmd = format!("cargo run -p screensaver --release --bin entry-board -- --seed {}", a.seed);
    let page = TEMPLATE
        .replace("__FONT__", &base64(FONT))
        .replace("__TITLE__", &html(fr("title")?))
        .replace("__INTRO__", &html(fr("intro")?))
        .replace("__NEXT__", &html(fr("next_seed")?))
        .replace("__BOXES__", &boxes)
        .replace("__CMD__", &html(&cmd))
        .replace("__SETTINGS__", &settings_js(&defaults))
        .replace("__PRESETS__", &format!("[{}]", presets.join(",")))
        .replace("__SPREADS__", &format!("[{}]", spread_list.join(",")))
        .replace("__DRAWN__", &format!("[{}]", drawn.join(",")))
        .replace("__ENTRY__", ENTRY_JS);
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
        for k in ["title", "intro", "seed", "next_seed", "light", "dark", "reduced", "strip", "inexact", "no_webgl", "settings", "Top", "Bottom", "Left", "Right", "start", "starts", "spread"] {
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
    fn the_settings_line_is_french() {
        assert_eq!(
            settings_line(&ENTRY_VARIANTS[0].params()),
            "bits 1 · grain 2 px · courbe 4,5 s · courbure 2,5 · gris 0 · rugosité 0,5"
        );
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
.nogl { padding: 0 12px; color: #c8a050; }
.views { padding: 0 12px; }
.cell { position: relative; width: 100%; overflow: hidden; background: #000; }
.cell.r { aspect-ratio: 16/9; }
.cell.s { height: 120px; }
.cap { margin: 2px 0 8px; }
.desk { position: absolute; inset: 0; background: linear-gradient(135deg,#6f86a3 0%,#9aa3ad 45%,#c9b896 100%); }
.desk canvas { position: absolute; inset: 0; inline-size: 100%; block-size: 100%; display: block; }
.w { position: absolute; background: #e9e9ea; border: 1px solid #8a8f96; box-shadow: 0 2px 6px rgba(0,0,0,.25); }
.w i { display: block; height: 8px; background: #d3d6da; border-bottom: 1px solid #b5b9be; }
.w b { display: block; height: 3px; margin: 5px 6px; background: #b9bcc1; border-radius: 2px; }
.w1 { left: 10%; top: 12%; width: 38%; height: 46%; }
.w2 { left: 30%; top: 26%; width: 42%; height: 48%; }
.task { position: absolute; left: 0; right: 0; bottom: 0; height: 9%; min-height: 8px; background: rgba(20,22,26,.72); display: flex; justify-content: center; align-items: center; gap: 6px; }
.task u { width: 8px; height: 8px; background: rgba(220,222,226,.75); border-radius: 2px; }
.desk.dark { background: linear-gradient(135deg,#232a37 0%,#1c1e24 45%,#2a2520 100%); }
.dark .w { background: #202020; border-color: #3a3a3a; box-shadow: 0 2px 6px rgba(0,0,0,.5); }
.dark .w i { background: #2b2b2b; border-bottom-color: #383838; }
.dark .w b { background: #4a4d52; }
.dark .w2 { background: #0c0c0c; }
.dark .w2 i { background: #1a1a1a; }
.dark .w2 b { background: #3c3f44; }
.dark .task { background: rgba(12,12,14,.85); }
.dark .task u { background: rgba(200,202,206,.55); }
</style></head><body>
<main>
<section class="box"><div class="t"><h1>__TITLE__</h1><p>__INTRO__</p><button id="next">__NEXT__</button><p class="small" id="drawn"></p></div></section>
__BOXES__<section class="box"><div class="t small">__CMD__</div></section>
</main>
<script>
"use strict";
const b64=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
__ENTRY__
const SETTINGS=__SETTINGS__, SETS=__PRESETS__, SPREADS=__SPREADS__, DRAWN=__DRAWN__;
const HOLD=1.5, FRAME=1000/30, START=+((/[#&]t=([\d.]+)/.exec(location.hash)||[0,0])[1]);
const DEF={}; for(const r of SETTINGS)DEF[r.name]=r.def;
const PRE=SETS.map(s=>Object.assign({},DEF,s));
for(const S of SPREADS)decodeSpread(S);
let cur=0;
const drawnEl=document.getElementById("drawn");
const showSeed=()=>{ drawnEl.textContent=DRAWN[cur]; };
showSeed();
const gl=document.createElement("canvas");
let R=null;
try{ R=EntryGL(gl); }catch(e){ R=null; }
const secs=Array.from(document.querySelectorAll("section[data-p]")).map(el=>({el,p:+el.dataset.p,vis:true,
  views:Array.from(el.querySelectorAll("canvas")).map(cv=>({cv,ctx:null,strip:cv.dataset.kind==="strip",key:""}))}));
if(!R){
  for(const s of secs){ s.el.querySelector(".nogl").hidden=false; s.el.querySelector(".views").hidden=true; }
}else{
  const dpr=()=>window.devicePixelRatio||1;
  const update=()=>{ const ex=dpr()%1!==0; for(const s of secs)s.el.querySelector(".inexact").hidden=!ex; };
  update();
  for(const s of secs)for(const v of s.views)v.ctx=v.cv.getContext("2d");
  const fit=v=>{
    const w=Math.round(v.cv.clientWidth*dpr()), h=Math.round(v.cv.clientHeight*dpr());
    if(!w||!h)return false;
    if(v.cv.width!==w||v.cv.height!==h){ v.cv.width=w; v.cv.height=h; v.key=""; }
    return true;
  };
  window.addEventListener("resize",()=>{ update(); for(const s of secs)for(const v of s.views)v.key=""; });
  document.getElementById("next").addEventListener("click",()=>{
    cur=(cur+1)%SPREADS.length; showSeed();
    for(const s of secs)for(const v of s.views)v.key="";
  });
  if("IntersectionObserver" in window){
    const io=new IntersectionObserver(es=>{ for(const e of es)secs.find(s=>s.el===e.target).vis=e.isIntersecting; });
    for(const s of secs){ s.vis=false; io.observe(s.el); }
  }
  let t0=null, last=-1e9;
  const loop=now=>{
    requestAnimationFrame(loop);
    if(now-last<FRAME)return;
    last=now;
    if(t0===null)t0=now;
    // #t=SECONDS starts every loop that far in, to look at one moment again.
    const clock=START+(now-t0)/1000, S=SPREADS[cur];
    for(const s of secs){
      if(!s.vis)continue;
      const set=PRE[s.p], end=entryEnd(S,set);
      const t=Math.min(clock%(end+HOLD),end);
      for(const v of s.views){
        if(!fit(v))continue;
        const key=cur+":"+v.cv.width+"x"+v.cv.height+":"+Math.round(t*30);
        if(key===v.key)continue;
        v.key=key;
        const W=v.cv.width, H=v.cv.height;
        gl.width=W; gl.height=H;
        R.setSpread(S);
        const view=v.strip
          ?{origin:[Math.floor((3840-W)/2),Math.floor((2160-H)/2)],width:3840,height:2160,scale:1,avg:false,raw:false}
          :{origin:[0,0],width:3840,height:2160,scale:3840/W,avg:true,raw:false};
        R.draw(t,set,view);
        v.ctx.clearRect(0,0,W,H);
        v.ctx.drawImage(gl,0,0);
      }
    }
  };
  requestAnimationFrame(loop);
}
</script>
</body></html>
"##;
