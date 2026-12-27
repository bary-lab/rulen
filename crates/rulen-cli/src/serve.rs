//! Zero-dependency pure-`std` split-pane interactive browser Live Studio (`rulen serve`).
//! Provides live editing across `.rulen`, Mermaid, Graphviz DOT, and JSON IR with sub-2ms
//! SVG preview, 6-theme switcher, `--sketch` toggle, quantitative layout score readout,
//! auto file-change hot reload, and 1-click SVG / HD PNG / HTML5 download.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use rulen_layout::{evaluate_scene, layout, layout_autofix};
use rulen_mcp::eval_to_json;
use rulen_mcp::json::{escape_json_str, parse_json, Json};
use rulen_parse::{detect_dialect, parse};
use rulen_render::{render_html, render_png, render_svg};
use rulen_theme::Theme;

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

const DEFAULT_STARTER: &str = r#"diagram: arch
direction: LR
theme: linear-dark
title: "rulen Live Studio"
subtitle: "Edit .rulen, Mermaid, Graphviz DOT, or JSON IR — instant sub-2ms preview"

client: "Browser / SDK" [shape=pill, icon=globe, tone=info]

group edge "Edge & API Plane" [icon=shield, tone=primary] {
  gw: "API Gateway" [icon=router, tone=primary, sub="TLS 1.3 · Auth"]
  svc: "Inference Engine" [icon=llm, tone=accent, sub="Streaming · Batch"]
}

db: "PostgreSQL 16" [shape=cylinder, icon=db, tone=success, sub="Primary Store"]
cache: "Redis Cache" [shape=cylinder, icon=cache, tone=warning, sub="Sub-ms Read"]

client -> gw: "HTTPS"
gw -> svc: "gRPC"
svc -> db: "Write"
svc --> cache: "Hot Read"
"#;

#[derive(Clone)]
struct StudioConfig {
    file_path: Option<PathBuf>,
    default_theme: String,
    default_sketch: bool,
    default_autofix: bool,
    default_legend: bool,
}

pub fn cmd_serve(args: &[String]) -> i32 {
    let mut file: Option<String> = None;
    let mut host = String::from("127.0.0.1");
    let mut port: u16 = 4172;
    let mut theme = String::from("linear-dark");
    let mut sketch = false;
    let mut autofix = true;
    let mut legend = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-p" | "--port" => {
                i += 1;
                match args.get(i).and_then(|s| s.parse::<u16>().ok()) {
                    Some(p) => port = p,
                    None => {
                        eprintln!("invalid --port value (expected 0..=65535)");
                        return 2;
                    }
                }
            }
            "--host" => {
                i += 1;
                if let Some(h) = args.get(i) {
                    host = h.clone();
                }
            }
            "-t" | "--theme" => {
                i += 1;
                if let Some(t) = args.get(i) {
                    theme = t.clone();
                }
            }
            "--sketch" => sketch = true,
            "--autofix" => autofix = true,
            "--no-autofix" => autofix = false,
            "--legend" => legend = true,
            val if file.is_none() => file = Some(val.to_string()),
            other => {
                eprintln!("unrecognized option: {other}");
                return 2;
            }
        }
        i += 1;
    }

    let file_path = file.map(PathBuf::from);
    if let Some(ref fp) = file_path
        && !fp.exists()
    {
        eprintln!("warning: '{}' does not exist yet; starting with starter template", fp.display());
    }

    let listener = match TcpListener::bind(format!("{host}:{port}")) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("failed binding {host}:{port}: {e}");
            return 1;
        }
    };
    let actual_addr = match listener.local_addr() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("failed reading bound address: {e}");
            return 1;
        }
    };

    println!("rulen studio listening on http://{actual_addr}");
    if let Some(ref fp) = file_path {
        println!("watching file: {}", fp.display());
    }
    let _ = std::io::stdout().flush();

    let cfg = Arc::new(StudioConfig {
        file_path,
        default_theme: theme,
        default_sketch: sketch,
        default_autofix: autofix,
        default_legend: legend,
    });

    for stream in listener.incoming() {
        match stream {
            Ok(conn) => {
                let cfg_ref = Arc::clone(&cfg);
                std::thread::spawn(move || {
                    handle_connection(conn, &cfg_ref);
                });
            }
            Err(e) => {
                eprintln!("accept error: {e}");
            }
        }
    }
    0
}

struct HttpRequest {
    method: String,
    path: String,
    query: String,
    body: Vec<u8>,
}

fn read_http_request(stream: &mut TcpStream) -> Option<HttpRequest> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let mut raw = Vec::with_capacity(4096);
    let mut chunk = [0u8; 2048];
    let header_end = loop {
        if raw.len() > MAX_HEADER_BYTES {
            return None;
        }
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        raw.extend_from_slice(&chunk[..n]);
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };

    let header_str = std::str::from_utf8(&raw[..header_end]).ok()?;
    let mut lines = header_str.split("\r\n");
    let req_line = lines.next()?;
    let mut parts = req_line.split_whitespace();
    let method = parts.next()?.to_ascii_uppercase();
    let target = parts.next()?;
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.to_string(), String::new()),
    };

    let mut content_len = 0usize;
    for line in lines {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("Content-Length")
        {
            content_len = v.trim().parse::<usize>().ok()?;
            if content_len > MAX_BODY_BYTES {
                return None;
            }
        }
    }

    let mut body = raw[header_end..].to_vec();
    while body.len() < content_len {
        let rem = content_len - body.len();
        let to_read = rem.min(chunk.len());
        let n = stream.read(&mut chunk[..to_read]).ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_len);

    Some(HttpRequest {
        method,
        path,
        query,
        body,
    })
}

fn send_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    extra_headers: &str,
    body: &[u8],
) {
    let hdr = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n{extra_headers}Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_connection(mut stream: TcpStream, cfg: &StudioConfig) {
    let Some(req) = read_http_request(&mut stream) else {
        return;
    };

    match (req.method.as_str(), req.path.as_str()) {
        ("OPTIONS", _) => {
            send_response(&mut stream, "204 No Content", "text/plain", "", b"");
        }
        ("GET", "/" | "/index.html") => {
            let html = build_studio_html(cfg);
            send_response(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                "",
                html.as_bytes(),
            );
        }
        ("GET", "/api/health") => {
            let file_json = cfg
                .file_path
                .as_ref()
                .map(|p| escape_json_str(&p.to_string_lossy()))
                .unwrap_or_else(|| "null".to_string());
            let payload = format!(
                r#"{{"status":"ok","version":{},"has_file":{},"file":{}}}"#,
                escape_json_str(env!("CARGO_PKG_VERSION")),
                cfg.file_path.is_some(),
                file_json
            );
            send_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                "",
                payload.as_bytes(),
            );
        }
        ("GET", "/api/file") => {
            let client_mtime = parse_query_u64(&req.query, "mtime");
            let payload = build_file_json(cfg, client_mtime);
            send_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                "",
                payload.as_bytes(),
            );
        }
        ("POST", "/api/render") => {
            let payload = handle_api_render(&req.body, cfg);
            send_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                "",
                payload.as_bytes(),
            );
        }
        ("POST", "/api/export") => {
            handle_api_export(&mut stream, &req.body, cfg);
        }
        _ => {
            let payload = r#"{"error":"not found"}"#;
            send_response(
                &mut stream,
                "404 Not Found",
                "application/json; charset=utf-8",
                "",
                payload.as_bytes(),
            );
        }
    }
}

fn parse_query_u64(query: &str, key: &str) -> Option<u64> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k == key
        {
            return v.parse::<u64>().ok();
        }
    }
    None
}

fn file_mtime_millis(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn build_file_json(cfg: &StudioConfig, client_mtime: Option<u64>) -> String {
    if let Some(ref fp) = cfg.file_path {
        let mtime = file_mtime_millis(fp);
        if let Some(cm) = client_mtime
            && cm == mtime
            && mtime > 0
        {
            return format!(r#"{{"has_file":true,"changed":false,"mtime":{mtime}}}"#);
        }
        let source = std::fs::read_to_string(fp).unwrap_or_else(|_| DEFAULT_STARTER.to_string());
        let name = fp
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| fp.to_string_lossy().into_owned());
        format!(
            r#"{{"has_file":true,"changed":true,"name":{},"mtime":{mtime},"source":{}}}"#,
            escape_json_str(&name),
            escape_json_str(&source)
        )
    } else {
        if client_mtime.is_some() {
            return r#"{"has_file":false,"changed":false,"mtime":0}"#.to_string();
        }
        format!(
            r#"{{"has_file":false,"changed":true,"name":"untitled.rulen","mtime":0,"source":{}}}"#,
            escape_json_str(DEFAULT_STARTER)
        )
    }
}

fn handle_api_render(body: &[u8], cfg: &StudioConfig) -> String {
    let raw = String::from_utf8_lossy(body);
    let req = match parse_json(&raw) {
        Ok(v) => v,
        Err(e) => {
            return format!(
                r#"{{"ok":false,"dialect":"unknown","error":{}}}"#,
                escape_json_str(&format!("invalid JSON body: {e}"))
            );
        }
    };
    let source = req.get("source").and_then(Json::as_str).unwrap_or("");
    let dialect = detect_dialect(source);
    let theme_req = req.get("theme").and_then(Json::as_str);
    let sketch = req
        .get("sketch")
        .and_then(Json::as_bool)
        .unwrap_or(cfg.default_sketch);
    let autofix = req
        .get("autofix")
        .and_then(Json::as_bool)
        .unwrap_or(cfg.default_autofix);
    let legend = req
        .get("legend")
        .and_then(Json::as_bool)
        .unwrap_or(cfg.default_legend);

    let t0 = Instant::now();
    let mut diag = match parse(source) {
        Ok(d) => d,
        Err(e) => {
            return format!(
                r#"{{"ok":false,"dialect":{},"error":{}}}"#,
                escape_json_str(dialect),
                escape_json_str(&e.to_string())
            );
        }
    };
    if sketch {
        diag.sketch = true;
    }
    if legend {
        diag.legend = true;
    }

    let (scene, eval) = if autofix {
        let (s, ev, _) = layout_autofix(&diag, 8);
        (s, ev)
    } else {
        let s = layout(&diag, 0);
        let ev = evaluate_scene(&s);
        (s, ev)
    };

    let theme_name = theme_req
        .filter(|t| !t.is_empty() && *t != "auto")
        .or(diag.theme.as_deref())
        .unwrap_or(&cfg.default_theme);
    let theme = Theme::by_name(theme_name);
    let svg = render_svg(&scene, &theme);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;

    format!(
        r#"{{"ok":true,"dialect":{},"kind":{},"theme":{},"render_ms":{ms:.2},"eval":{},"svg":{}}}"#,
        escape_json_str(dialect),
        escape_json_str(diag.kind.as_str()),
        escape_json_str(theme.name),
        eval_to_json(&eval),
        escape_json_str(&svg)
    )
}

fn handle_api_export(stream: &mut TcpStream, body: &[u8], cfg: &StudioConfig) {
    let raw = String::from_utf8_lossy(body);
    let req = match parse_json(&raw) {
        Ok(v) => v,
        Err(e) => {
            let msg = format!(r#"{{"error":{}}}"#, escape_json_str(&e));
            send_response(
                stream,
                "400 Bad Request",
                "application/json; charset=utf-8",
                "",
                msg.as_bytes(),
            );
            return;
        }
    };
    let source = req.get("source").and_then(Json::as_str).unwrap_or("");
    let format = req
        .get("format")
        .and_then(Json::as_str)
        .unwrap_or("svg")
        .to_ascii_lowercase();
    let theme_req = req.get("theme").and_then(Json::as_str);
    let sketch = req
        .get("sketch")
        .and_then(Json::as_bool)
        .unwrap_or(cfg.default_sketch);
    let autofix = req
        .get("autofix")
        .and_then(Json::as_bool)
        .unwrap_or(cfg.default_autofix);
    let legend = req
        .get("legend")
        .and_then(Json::as_bool)
        .unwrap_or(cfg.default_legend);
    let scale = req
        .get("scale")
        .and_then(Json::as_f64)
        .unwrap_or(2.0)
        .clamp(0.5, 4.0);

    let mut diag = match parse(source) {
        Ok(d) => d,
        Err(e) => {
            let msg = format!(r#"{{"error":{}}}"#, escape_json_str(&e.to_string()));
            send_response(
                stream,
                "400 Bad Request",
                "application/json; charset=utf-8",
                "",
                msg.as_bytes(),
            );
            return;
        }
    };
    if sketch {
        diag.sketch = true;
    }
    if legend {
        diag.legend = true;
    }
    let scene = if autofix {
        layout_autofix(&diag, 10).0
    } else {
        layout(&diag, 0)
    };
    let theme_name = theme_req
        .filter(|t| !t.is_empty() && *t != "auto")
        .or(diag.theme.as_deref())
        .unwrap_or(&cfg.default_theme);
    let theme = Theme::by_name(theme_name);

    match format.as_str() {
        "png" => {
            let png = render_png(&scene, &theme, scale);
            send_response(
                stream,
                "200 OK",
                "image/png",
                "Content-Disposition: attachment; filename=\"rulen-diagram.png\"\r\n",
                &png,
            );
        }
        "html" => {
            let html = render_html(&scene, &theme);
            send_response(
                stream,
                "200 OK",
                "text/html; charset=utf-8",
                "Content-Disposition: attachment; filename=\"rulen-diagram.html\"\r\n",
                html.as_bytes(),
            );
        }
        _ => {
            let svg = render_svg(&scene, &theme);
            send_response(
                stream,
                "200 OK",
                "image/svg+xml; charset=utf-8",
                "Content-Disposition: attachment; filename=\"rulen-diagram.svg\"\r\n",
                svg.as_bytes(),
            );
        }
    }
}

fn build_studio_html(cfg: &StudioConfig) -> String {
    let ver = env!("CARGO_PKG_VERSION");
    let def_theme = escape_json_str(&cfg.default_theme);
    let def_sketch = if cfg.default_sketch { "true" } else { "false" };
    let def_autofix = if cfg.default_autofix { "true" } else { "false" };
    let def_legend = if cfg.default_legend { "true" } else { "false" };

    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width,initial-scale=1"/>
<title>rulen {ver} — Live Studio</title>
<style>
*{{box-sizing:border-box;margin:0;padding:0}}
:root{{--bg:#0b0e14;--panel:#111621;--bd:#232b3b;--fg:#e2e8f0;--mut:#94a3b8;--acc:#818cf8;--ok:#34d399;--warn:#fbbf24;--err:#f87171}}
html,body{{height:100%;background:var(--bg);color:var(--fg);font-family:Inter,-apple-system,BlinkMacSystemFont,sans-serif;overflow:hidden}}
header{{height:48px;display:flex;align-items:center;gap:8px;padding:0 14px;background:var(--panel);border-bottom:1px solid var(--bd);font-size:12px}}
.brand{{font-weight:700;font-size:14px;letter-spacing:-.02em;display:flex;align-items:center;gap:7px;margin-right:4px}}
.dot{{width:8px;height:8px;border-radius:99px;background:var(--acc);box-shadow:0 0 10px var(--acc)}}
.pill{{padding:2px 8px;border-radius:99px;font-family:ui-monospace,Menlo,monospace;font-size:10.5px;border:1px solid var(--bd);color:var(--mut);background:#0f1420}}
.pill.ok{{color:var(--ok);border-color:#10b98155;background:#10b98114}}
.pill.warn{{color:var(--warn);border-color:#f59e0b55;background:#f59e0b14}}
.pill.err{{color:var(--err);border-color:#ef444455;background:#ef444418}}
select,button{{background:#161d2b;color:var(--fg);border:1px solid var(--bd);border-radius:7px;padding:5px 9px;font-size:11.5px;cursor:pointer;outline:none}}
select:hover,button:hover{{border-color:var(--acc)}}
button.on{{border-color:var(--acc);background:#6366f129;color:#c7d2fe}}
.sp{{flex:1}}
main{{display:flex;height:calc(100% - 48px)}}
#left{{width:41%;min-width:260px;display:flex;flex-direction:column;border-right:1px solid var(--bd);background:#0d111a}}
.pane-bar{{height:34px;display:flex;align-items:center;gap:8px;padding:0 12px;border-bottom:1px solid var(--bd);font-size:11px;color:var(--mut)}}
#ed{{flex:1;width:100%;resize:none;border:none;outline:none;padding:14px;background:transparent;color:#e2e8f0;font-family:ui-monospace,'JetBrains Mono',Menlo,monospace;font-size:12.5px;line-height:1.55;tab-size:2}}
#errbar{{display:none;padding:8px 12px;background:#450a0a;border-top:1px solid #ef444466;color:#fecaca;font-family:ui-monospace,Menlo,monospace;font-size:11px;white-space:pre-wrap;max-height:120px;overflow:auto}}
#right{{flex:1;position:relative;overflow:hidden;cursor:grab;background:radial-gradient(circle at 1px 1px,#1e293b 1px,transparent 0) 0 0/22px 22px}}
#right.drag{{cursor:grabbing}}
#vp{{position:absolute;top:0;left:0;transform-origin:0 0;will-change:transform}}
.zoombar{{position:absolute;bottom:14px;right:14px;display:flex;gap:5px;align-items:center;padding:5px 8px;border-radius:10px;background:#111621e8;border:1px solid var(--bd);backdrop-filter:blur(8px)}}
.zoombar span{{font-family:ui-monospace,Menlo,monospace;font-size:11px;color:var(--mut);min-width:38px;text-align:center}}
</style>
</head>
<body>
<header>
  <div class="brand"><span class="dot"></span>rulen <span style="color:var(--mut);font-weight:500">v{ver}</span></div>
  <span id="dialect" class="pill">AUTO</span>
  <select id="theme" title="Studio Theme">
    <option value="linear-dark">Linear Dark</option>
    <option value="stripe-light">Stripe Light</option>
    <option value="blueprint">Blueprint</option>
    <option value="notion">Notion Editorial</option>
    <option value="nord">Nord Aurora</option>
    <option value="vercel-mono">Vercel Mono</option>
  </select>
  <button id="btn-sketch" title="Whiteboard Hand-Drawn Sketch Mode">Sketch</button>
  <button id="btn-auto" title="Multi-seed Layout Autofix">Autofix</button>
  <button id="btn-legend" title="Auto Legend Bar">Legend</button>
  <span class="sp"></span>
  <span id="score" class="pill ok">ready</span>
  <button id="dl-svg">SVG</button>
  <button id="dl-png">HD PNG</button>
  <button id="dl-html">HTML5</button>
</header>
<main>
  <section id="left">
    <div class="pane-bar">
      <span id="fname">untitled.rulen</span>
      <span class="sp"></span>
      <select id="preset" title="Load Example">
        <option value="">Examples…</option>
        <option value="rulen">Architecture (.rulen)</option>
        <option value="mermaid">Mermaid Styled Flowchart</option>
        <option value="mindmap">Mermaid Mindmap</option>
        <option value="gantt">Mermaid Gantt Roadmap</option>
        <option value="dot">Graphviz DOT</option>
        <option value="json">Structured JSON IR</option>
      </select>
    </div>
    <textarea id="ed" spellcheck="false" autocomplete="off"></textarea>
    <div id="errbar"></div>
  </section>
  <section id="right">
    <div id="vp"></div>
    <div class="zoombar">
      <button id="zo">−</button><span id="zl">100%</span><button id="zi">+</button><button id="fit">Fit</button>
    </div>
  </section>
</main>
<script>
const ed=document.getElementById('ed'),vp=document.getElementById('vp'),stage=document.getElementById('right'),
  errbar=document.getElementById('errbar'),scoreEl=document.getElementById('score'),dialectEl=document.getElementById('dialect'),
  fnameEl=document.getElementById('fname'),themeSel=document.getElementById('theme'),zl=document.getElementById('zl'),
  bSk=document.getElementById('btn-sketch'),bAu=document.getElementById('btn-auto'),bLg=document.getElementById('btn-legend');
const state={{theme:{def_theme},sketch:{def_sketch},autofix:{def_autofix},legend:{def_legend},mtime:0,hasFile:false,firstFit:true}};
themeSel.value=state.theme;
function syncBtns(){{bSk.classList.toggle('on',state.sketch);bAu.classList.toggle('on',state.autofix);bLg.classList.toggle('on',state.legend);}}
syncBtns();
let sc=1,tx=0,ty=0,drag=false,lx=0,ly=0,timer=null;
function applyTf(){{vp.style.transform=`translate(${{tx}}px,${{ty}}px) scale(${{sc}})`;zl.textContent=Math.round(sc*100)+'%';}}
function fit(){{const svg=vp.querySelector('svg');if(!svg)return;const sw=+svg.getAttribute('width')||800,sh=+svg.getAttribute('height')||500,r=stage.getBoundingClientRect();sc=Math.min((r.width-48)/sw,(r.height-48)/sh,1.4);tx=(r.width-sw*sc)/2;ty=(r.height-sh*sc)/2;applyTf();}}
function zoomAt(f,cx,cy){{const ns=Math.min(Math.max(sc*f,0.18),6);tx=cx-(cx-tx)*(ns/sc);ty=cy-(cy-ty)*(ns/sc);sc=ns;applyTf();}}
stage.addEventListener('wheel',e=>{{e.preventDefault();const r=stage.getBoundingClientRect();zoomAt(e.deltaY<0?1.12:0.89,e.clientX-r.left,e.clientY-r.top);}},{{passive:false}});
stage.addEventListener('pointerdown',e=>{{if(e.target.closest('.zoombar'))return;drag=true;lx=e.clientX;ly=e.clientY;stage.classList.add('drag');}});
addEventListener('pointermove',e=>{{if(!drag)return;tx+=e.clientX-lx;ty+=e.clientY-ly;lx=e.clientX;ly=e.clientY;applyTf();}});
addEventListener('pointerup',()=>{{drag=false;stage.classList.remove('drag');}});
document.getElementById('zi').onclick=()=>zoomAt(1.2,stage.clientWidth/2,stage.clientHeight/2);
document.getElementById('zo').onclick=()=>zoomAt(0.83,stage.clientWidth/2,stage.clientHeight/2);
document.getElementById('fit').onclick=fit;
async function doRender(){{
  try{{
    const res=await fetch('/api/render',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{source:ed.value,theme:state.theme,sketch:state.sketch,autofix:state.autofix,legend:state.legend}})}});
    const j=await res.json();
    dialectEl.textContent=(j.dialect||'auto').toUpperCase()+(j.kind?' · '+j.kind:'');
    if(!j.ok){{errbar.textContent=j.error||'parse error';errbar.style.display='block';scoreEl.className='pill err';scoreEl.textContent='parse error';return;}}
    errbar.style.display='none';vp.innerHTML=j.svg;
    const ev=j.eval;const cls=ev.score>=94?'ok':ev.score>=80?'warn':'err';
    scoreEl.className='pill '+cls;
    scoreEl.textContent=`${{ev.score.toFixed(1)}}/100 · ${{ev.edge_crossings}} cross · ${{ev.node_overlaps}} ovl · ${{j.render_ms.toFixed(1)}}ms`;
    if(state.firstFit){{state.firstFit=false;fit();}}
  }}catch(e){{scoreEl.className='pill err';scoreEl.textContent='offline';}}
}}
function schedule(){{clearTimeout(timer);timer=setTimeout(doRender,70);}}
ed.addEventListener('input',schedule);
ed.addEventListener('keydown',e=>{{if(e.key==='Tab'){{e.preventDefault();const s=ed.selectionStart,en=ed.selectionEnd;ed.value=ed.value.slice(0,s)+'  '+ed.value.slice(en);ed.selectionStart=ed.selectionEnd=s+2;schedule();}}}});
themeSel.onchange=()=>{{state.theme=themeSel.value;doRender();}};
bSk.onclick=()=>{{state.sketch=!state.sketch;syncBtns();doRender();}};
bAu.onclick=()=>{{state.autofix=!state.autofix;syncBtns();doRender();}};
bLg.onclick=()=>{{state.legend=!state.legend;syncBtns();doRender();}};
async function exportFmt(fmt,ext){{
  const res=await fetch('/api/export',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{source:ed.value,theme:state.theme,sketch:state.sketch,autofix:state.autofix,legend:state.legend,format:fmt,scale:2.0}})}});
  if(!res.ok)return;const blob=await res.blob();const a=document.createElement('a');a.href=URL.createObjectURL(blob);a.download='rulen-diagram.'+ext;a.click();
}}
document.getElementById('dl-svg').onclick=()=>exportFmt('svg','svg');
document.getElementById('dl-png').onclick=()=>exportFmt('png','png');
document.getElementById('dl-html').onclick=()=>exportFmt('html','html');
const PRESETS={{
  rulen:`diagram: arch\ndirection: LR\ntitle: "Zero-Trust Microservices"\ncli: "Client" [shape=pill, icon=globe, tone=info]\ngroup mesh "Compute Mesh" [icon=k8s, tone=primary] {{\n  gw: "Envoy Gateway" [icon=router, tone=primary]\n  api: "Order API" [icon=server, tone=accent]\n}}\ndb: "PostgreSQL" [shape=cylinder, icon=db, tone=success]\ncli -> gw: "TLS 1.3"\ngw -> api: "gRPC"\napi -> db: "SQL"`,
  mermaid:`%%{{init: {{'theme': 'dark'}}}}%%\nflowchart LR\n  classDef edge fill:#0c4a6e,stroke:#38bdf8,color:#e0f2fe,stroke-width:2px\n  classDef data fill:#064e3b,stroke:#10b981,color:#d1fae5\n  U([Client]):::edge -->|HTTPS| GW[API Gateway]:::edge\n  GW -->|gRPC| DB[(Postgres 16)]:::data\n  linkStyle 0 stroke:#38bdf8,stroke-width:2px`,
  mindmap:`mindmap\n  root((AI Platform))\n    Inference\n      vLLM Serving\n      KV Cache\n    Data\n      Vector Index\n      Feature Store\n    Safety\n      ))Guardrails((\n      )Audit Cloud(`,
  gantt:`gantt\n  title Release Roadmap\n  section Core\n  Parser & Layout :done, p1, 2026-01-05, 14d\n  Live Studio     :active, p2, after p1, 10d\n  GA Launch       :milestone, after p2, 0d`,
  dot:`digraph G {{\n  rankdir=LR;\n  edge_gw [label="Edge Gateway\\nTLS 1.3"];\n  subgraph cluster_app {{\n    label="App Tier";\n    api [label="API Server"];\n    db [label="Postgres", shape=cylinder];\n  }}\n  edge_gw -> api -> db;\n}}`,
  json:`{{"kind":"flow","direction":"LR","title":"JSON IR Pipeline","nodes":[{{"id":"a","label":"Prompt","shape":"pill","tone":"info"}},{{"id":"b","label":"LLM JSON","icon":"llm","tone":"primary"}},{{"id":"c","label":"rulen PNG","icon":"metrics","tone":"success"}}],"edges":[{{"from":"a","to":"b","label":"schema"}},{{"from":"b","to":"c","label":"0 syntax errors"}}]}}`
}};
document.getElementById('preset').onchange=e=>{{const k=e.target.value;if(k&&PRESETS[k]){{ed.value=PRESETS[k];state.firstFit=true;doRender();}}e.target.value='';}};
async function loadFile(poll){{
  try{{
    const q=poll?`?mtime=${{state.mtime}}`:'';
    const r=await fetch('/api/file'+q);const j=await r.json();
    state.hasFile=!!j.has_file;
    if(j.changed&&typeof j.source==='string'){{state.mtime=j.mtime||0;if(j.name)fnameEl.textContent=j.name;ed.value=j.source;state.firstFit=true;doRender();}}
  }}catch(_){{}}
}}
loadFile(false);
setInterval(()=>{{if(state.hasFile)loadFile(true);}},600);
</script>
</body>
</html>"##
    )
}
