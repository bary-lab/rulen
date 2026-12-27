//! Self-contained, zero-dependency interactive HTML5 diagram viewer for `rulen` (`--format html`).
//! Embeds clean vector SVG + interactive pan/zoom, live node search, hover/click inspector, and SVG download.

use std::fmt::Write;

use rulen_ast::LayoutScene;
use rulen_theme::Theme;

use crate::svg::render_svg;

pub fn render_html(scene: &LayoutScene, theme: &Theme) -> String {
    let svg = render_svg(scene, theme);
    let title = scene.title.as_deref().unwrap_or("rulen Diagram");
    let bg = theme.bg.to_hex();
    let panel_bg = theme.card_top.to_hex();
    let border = theme.card_border.to_hex();
    let fg = theme.text_primary.to_hex();
    let muted = theme.text_secondary.to_hex();
    let accent = theme.primary.to_hex();

    // Serialize lightweight node/edge/roadmap metadata JSON for the click inspector & search bar
    let mut nodes_json = String::from("[");
    let mut item_count = 0usize;
    for n in &scene.nodes {
        if item_count > 0 {
            nodes_json.push(',');
        }
        item_count += 1;
        let _ = write!(
            nodes_json,
            r#"{{"id":{},"label":{},"sub":{},"badge":{},"x":{:.1},"y":{:.1},"w":{:.1},"h":{:.1}}}"#,
            js_str(&n.id),
            js_str(&n.label),
            js_str(n.subtitle.as_deref().unwrap_or("")),
            js_str(n.badge.as_deref().unwrap_or("")),
            n.rect.x,
            n.rect.y,
            n.rect.w,
            n.rect.h
        );
    }
    for col in &scene.timeline_cols {
        for (ei, (cr, lines)) in col.event_cards.iter().enumerate() {
            if item_count > 0 {
                nodes_json.push(',');
            }
            item_count += 1;
            let _ = write!(
                nodes_json,
                r#"{{"id":{},"label":{},"sub":{},"badge":{},"x":{:.1},"y":{:.1},"w":{:.1},"h":{:.1}}}"#,
                js_str(&format!("tl_{}_{ei}", col.period_label)),
                js_str(&lines.join(" ")),
                js_str(col.section.as_deref().unwrap_or("")),
                js_str(&col.period_label),
                cr.x,
                cr.y,
                cr.w,
                cr.h
            );
        }
    }
    if let Some(ref gantt) = scene.gantt {
        for b in &gantt.bars {
            if item_count > 0 {
                nodes_json.push(',');
            }
            item_count += 1;
            let _ = write!(
                nodes_json,
                r#"{{"id":{},"label":{},"sub":{},"badge":{},"x":{:.1},"y":{:.1},"w":{:.1},"h":{:.1}}}"#,
                js_str(&b.id),
                js_str(&b.label),
                js_str(if b.is_milestone { "Milestone" } else { "Task" }),
                js_str(&b.meta_label),
                b.bar_rect.x,
                b.bar_rect.y,
                b.bar_rect.w,
                b.bar_rect.h
            );
        }
    }
    if let Some(ref pie) = scene.pie {
        for (i, sl) in pie.slices.iter().enumerate() {
            if item_count > 0 {
                nodes_json.push(',');
            }
            item_count += 1;
            let _ = write!(
                nodes_json,
                r#"{{"id":{},"label":{},"sub":{},"badge":{},"x":{:.1},"y":{:.1},"w":{:.1},"h":{:.1}}}"#,
                js_str(&format!("pie_{i}")),
                js_str(&sl.label),
                js_str(&format!("Value: {:.1}", sl.value)),
                js_str(&format!("{:.1}%", sl.percent)),
                sl.legend_rect.x,
                sl.legend_rect.y,
                sl.legend_rect.w,
                sl.legend_rect.h
            );
        }
    }
    if let Some(ref quad) = scene.quadrant {
        for (i, pt) in quad.points.iter().enumerate() {
            if item_count > 0 {
                nodes_json.push(',');
            }
            item_count += 1;
            let _ = write!(
                nodes_json,
                r#"{{"id":{},"label":{},"sub":{},"badge":{},"x":{:.1},"y":{:.1},"w":{:.1},"h":{:.1}}}"#,
                js_str(&format!("q_{i}")),
                js_str(&pt.label),
                js_str(&format!("x={:.2}, y={:.2}", pt.x_norm, pt.y_norm)),
                js_str("Point"),
                pt.label_rect.x,
                pt.label_rect.y,
                pt.label_rect.w,
                pt.label_rect.h
            );
        }
    }
    nodes_json.push(']');

    let mut edges_json = String::from("[");
    for (i, e) in scene.edges.iter().enumerate() {
        if i > 0 {
            edges_json.push(',');
        }
        let _ = write!(
            edges_json,
            r#"{{"from":{},"to":{},"label":{}}}"#,
            js_str(&e.from),
            js_str(&e.to),
            js_str(e.label.as_deref().unwrap_or(""))
        );
    }
    edges_json.push(']');

    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width,initial-scale=1"/>
<title>{title_esc} — rulen</title>
<style>
*{{box-sizing:border-box;margin:0;padding:0}}
html,body{{width:100%;height:100%;overflow:hidden;background:{bg};color:{fg};font-family:Inter,-apple-system,BlinkMacSystemFont,'SF Pro Text',sans-serif}}
#stage{{position:fixed;inset:0;cursor:grab;overflow:hidden;touch-action:none}}
#stage.drag{{cursor:grabbing}}
#vp{{transform-origin:0 0;position:absolute;top:0;left:0;will-change:transform}}
.bar{{position:fixed;bottom:18px;left:50%;transform:translateX(-50%);display:flex;align-items:center;gap:6px;padding:6px 10px;border-radius:12px;background:{panel_bg}e8;border:1px solid {border};backdrop-filter:blur(10px);box-shadow:0 8px 28px rgba(0,0,0,.35);z-index:20}}
.bar button,.bar input{{background:transparent;color:{fg};border:1px solid {border};border-radius:7px;padding:5px 9px;font-size:12px;cursor:pointer;outline:none}}
.bar button:hover{{border-color:{accent};color:{accent}}}
.bar input{{width:165px;cursor:text}}
.bar input:focus{{border-color:{accent}}}
.bar .z{{font-family:ui-monospace,Menlo,monospace;font-size:11px;color:{muted};min-width:42px;text-align:center}}
#insp{{position:fixed;top:16px;right:16px;width:270px;padding:14px 16px;border-radius:12px;background:{panel_bg}f0;border:1px solid {border};backdrop-filter:blur(10px);box-shadow:0 10px 32px rgba(0,0,0,.35);z-index:20;display:none;font-size:12px;line-height:1.5}}
#insp h3{{font-size:14px;margin-bottom:4px;color:{fg}}}
#insp .sub{{color:{muted};font-size:11px;margin-bottom:8px}}
#insp .tag{{display:inline-block;padding:2px 7px;border-radius:99px;background:{accent}24;color:{accent};font-family:ui-monospace,Menlo,monospace;font-size:10px;margin-bottom:8px}}
#insp ul{{list-style:none;margin-top:6px;border-top:1px solid {border};padding-top:6px;color:{muted}}}
#insp li{{padding:2px 0;font-size:11px}}
#hl{{position:absolute;pointer-events:none;border:2px solid {accent};border-radius:12px;box-shadow:0 0 0 4px {accent}33;display:none;transition:all .15s ease}}
</style>
</head>
<body>
<div id="stage"><div id="vp">{svg}<div id="hl"></div></div></div>
<div id="insp"></div>
<div class="bar">
  <input id="q" type="search" placeholder="Find node (/)..." aria-label="Search nodes"/>
  <button id="zi" title="Zoom In (+)">+</button>
  <span class="z" id="zl">100%</span>
  <button id="zo" title="Zoom Out (-)">−</button>
  <button id="fit" title="Fit Screen (F)">Fit</button>
  <button id="dl" title="Download SVG">SVG</button>
</div>
<script>
const NODES={nodes_json},EDGES={edges_json};
const st=document.getElementById('stage'),vp=document.getElementById('vp'),svg=vp.querySelector('svg'),hl=document.getElementById('hl'),insp=document.getElementById('insp'),zl=document.getElementById('zl'),q=document.getElementById('q');
const sw=+svg.getAttribute('width')||1000,sh=+svg.getAttribute('height')||700;
let sc=1,tx=0,ty=0,drag=false,lx=0,ly=0;
function apply(){{vp.style.transform=`translate(${{tx}}px,${{ty}}px) scale(${{sc}})`;zl.textContent=Math.round(sc*100)+'%';}}
function fit(){{const pad=48;sc=Math.min((innerWidth-pad)/sw,(innerHeight-pad-50)/sh,1.5);tx=(innerWidth-sw*sc)/2;ty=(innerHeight-sh*sc)/2-14;apply();}}
function zoomAt(f,cx,cy){{const ns=Math.min(Math.max(sc*f,0.18),6);tx=cx-(cx-tx)*(ns/sc);ty=cy-(cy-ty)*(ns/sc);sc=ns;apply();}}
st.addEventListener('wheel',e=>{{e.preventDefault();zoomAt(e.deltaY<0?1.12:0.89,e.clientX,e.clientY);}},{{passive:false}});
st.addEventListener('pointerdown',e=>{{if(e.target.closest('.bar')||e.target.closest('#insp'))return;drag=true;lx=e.clientX;ly=e.clientY;st.classList.add('drag');}});
addEventListener('pointermove',e=>{{if(!drag)return;tx+=e.clientX-lx;ty+=e.clientY-ly;lx=e.clientX;ly=e.clientY;apply();}});
addEventListener('pointerup',()=>{{drag=false;st.classList.remove('drag');}});
st.addEventListener('dblclick',fit);
st.addEventListener('click',e=>{{const sx=(e.clientX-tx)/sc,sy=(e.clientY-ty)/sc;const hit=NODES.find(n=>sx>=n.x&&sx<=n.x+n.w&&sy>=n.y&&sy<=n.y+n.h);if(hit)focusNode(hit,false);else{{insp.style.display='none';hl.style.display='none';}}}});
function focusNode(n,center){{hl.style.display='block';hl.style.left=(n.x-4)+'px';hl.style.top=(n.y-4)+'px';hl.style.width=(n.w+8)+'px';hl.style.height=(n.h+8)+'px';const out=EDGES.filter(e=>e.from===n.id),inc=EDGES.filter(e=>e.to===n.id);insp.innerHTML=`<h3>${{n.label}}</h3>${{n.badge?`<span class="tag">${{n.badge}}</span>`:''}}${{n.sub?`<div class="sub">${{n.sub}}</div>`:''}}<ul>${{inc.map(e=>`<li>← ${{e.from}}${{e.label?': '+e.label:''}}</li>`).join('')}}${{out.map(e=>`<li>→ ${{e.to}}${{e.label?': '+e.label:''}}</li>`).join('')}}</ul>`;insp.style.display='block';if(center){{sc=Math.max(sc,1.0);tx=innerWidth/2-(n.x+n.w/2)*sc;ty=innerHeight/2-(n.y+n.h/2)*sc;apply();}}}}
q.addEventListener('input',()=>{{const v=q.value.trim().toLowerCase();if(!v){{hl.style.display='none';insp.style.display='none';return;}}const hit=NODES.find(n=>n.label.toLowerCase().includes(v)||n.id.toLowerCase().includes(v)||n.sub.toLowerCase().includes(v));if(hit)focusNode(hit,true);}});
document.getElementById('zi').onclick=()=>zoomAt(1.2,innerWidth/2,innerHeight/2);
document.getElementById('zo').onclick=()=>zoomAt(0.83,innerWidth/2,innerHeight/2);
document.getElementById('fit').onclick=fit;
document.getElementById('dl').onclick=()=>{{const b=new Blob([svg.outerHTML],{{type:'image/svg+xml'}});const a=document.createElement('a');a.href=URL.createObjectURL(b);a.download='diagram.svg';a.click();}};
addEventListener('keydown',e=>{{if(document.activeElement===q)return;if(e.key==='/'){{e.preventDefault();q.focus();}}else if(e.key==='f'||e.key==='F'||e.key==='0')fit();else if(e.key==='+'||e.key==='=')zoomAt(1.2,innerWidth/2,innerHeight/2);else if(e.key==='-')zoomAt(0.83,innerWidth/2,innerHeight/2);}});
addEventListener('resize',fit);fit();
</script>
</body>
</html>"##,
        title_esc = html_esc(title),
    )
}

fn html_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn js_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
