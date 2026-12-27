//! Slim AI-Native MCP stdio server (`< 1,000` schema tokens) for `rulen`.

pub mod json;

use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;

use rulen_ast::LayoutEval;
use rulen_layout::{evaluate_scene, layout, layout_autofix};
use rulen_parse::{parse, to_rulen_dsl};
use rulen_render::{render_ascii, render_html, render_png, render_svg, render_unicode};
use rulen_theme::{icons::all_icon_names, Theme};

use crate::json::{escape_json_str, parse_json, Json};

/// Compact MCP `tools/list` schema JSON (strictly < 1,000 tokens!).
pub const TOOLS_LIST_JSON: &str = r#"{"tools":[{"name":"render_diagram","description":"Render Rulen DSL, Mermaid, DOT, or JSON diagram to SVG, multimodal PNG (returns image block), interactive HTML, Unicode, or ASCII with autofix and sketch mode.","inputSchema":{"type":"object","properties":{"source":{"type":"string","description":"Rulen DSL, Mermaid, DOT, or JSON graph source"},"format":{"type":"string","enum":["svg","png","html","unicode","ascii"]},"theme":{"type":"string","enum":["linear-dark","stripe-light","blueprint","notion","nord","vercel-mono"]},"autofix":{"type":"boolean"},"sketch":{"type":"boolean"},"legend":{"type":"boolean"},"scale":{"type":"number"},"output_path":{"type":"string","description":"Optional file path to save output"}},"required":["source"]}},{"name":"eval_layout","description":"Score diagram layout quality (crossings, overlaps, edge length, aspect ratio) and optionally optimize across seeds.","inputSchema":{"type":"object","properties":{"source":{"type":"string"},"autofix":{"type":"boolean"},"seeds":{"type":"integer"}},"required":["source"]}},{"name":"convert_mermaid","description":"Convert Mermaid, Graphviz DOT, or JSON graph into clean native Rulen DSL.","inputSchema":{"type":"object","properties":{"source":{"type":"string"}},"required":["source"]}},{"name":"list_capabilities","description":"List themes, icons, formats, and a compact Rulen DSL syntax cheat sheet.","inputSchema":{"type":"object","properties":{}}}]}"#;

/// Compact (~250 tokens) AI-native Rulen DSL cheat sheet exposed via MCP `prompts/get`, `list_capabilities`, and `rulen guide`.
pub const SYNTAX_GUIDE: &str = r#"# rulen DSL Quick Sheet (also accepts Mermaid, Graphviz DOT, and JSON IR)
Directives:
  diagram: arch|flow|sequence|state|er|grid
  direction: TB|LR|BT|RL
  theme: linear-dark|stripe-light|blueprint|notion|nord|vercel-mono
  title: "..."  |  subtitle: "..."  |  sketch: true  |  legend: auto  |  autonumber: true

Nodes & Containers:
  id: "Label" [shape=card|cylinder|diamond|queue|pill|circle|hexagon|cloud, icon=server|db|cache|queue|gpu|llm|router|k8s|shield|globe|mesh|tensor|memory, sub="Detail", badge="TAG", tone=primary|accent|success|warning|danger|info|muted]
  group vpc "AWS VPC" [icon=cloud, badge="us-east-1", tone=primary] { ... }
  tier t1 "Tier 1" [icon=layers, tone=info] { ... }

Edges:
  a -> b: "solid"  |  a --> b: "dashed" [tone=warning]  |  a ..> b: "dotted"  |  a ==> b: "thick"

Sequence:
  actor u "User" [icon=user]  |  participant s "API" [icon=server]
  u ->>+ s: "call"  |  s -->>- u: "reply"  |  == Phase ==  |  note over u, s: "..."
  loop "Retry" { ... }  |  par "A" { ... } and "B" { ... }  |  alt "Ok" { ... } else "Err" { ... }

ER:
  entity orders "orders" [tone=accent] { id: uuid [pk] ; user_id: uuid [fk] }
  users ||--o{ orders: "places""#;

/// Run the MCP stdio JSON-RPC 2.0 event loop (supports both line-delimited JSON and Content-Length framing).
pub fn run_stdio() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = stdout.lock();

    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let (payload, use_content_length) = if let Some((hdr_name, rest)) = trimmed.split_once(':')
            && hdr_name.trim().eq_ignore_ascii_case("Content-Length")
        {
            let len: usize = rest.trim().parse().unwrap_or(0);
            if len > 64 * 1024 * 1024 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Content-Length exceeds 64 MiB limit",
                ));
            }
            // Drain headers until blank line
            loop {
                let mut hdr = String::new();
                if reader.read_line(&mut hdr)? == 0 || hdr.trim().is_empty() {
                    break;
                }
            }
            let mut buf = vec![0u8; len];
            io::Read::read_exact(&mut reader, &mut buf)?;
            (String::from_utf8_lossy(&buf).into_owned(), true)
        } else {
            (trimmed.to_string(), false)
        };

        if let Some(reply) = handle_jsonrpc_message(&payload) {
            if use_content_length {
                write!(writer, "Content-Length: {}\r\n\r\n{}", reply.len(), reply)?;
            } else {
                writeln!(writer, "{reply}")?;
            }
            writer.flush()?;
        }
    }

    Ok(())
}

/// Process a single JSON-RPC 2.0 request and return an optional response string.
pub fn handle_jsonrpc_message(raw: &str) -> Option<String> {
    let req = match parse_json(raw) {
        Ok(v) => v,
        Err(e) => {
            return Some(format!(
                r#"{{"jsonrpc":"2.0","id":null,"error":{{"code":-32700,"message":{}}}}}"#,
                escape_json_str(&e)
            ));
        }
    };

    let id_json = req
        .get("id")
        .map(Json::to_json_string)
        .unwrap_or_else(|| "null".to_string());
    let has_id = req.get("id").is_some();
    let method = req.get("method").and_then(Json::as_str).unwrap_or("");

    // Notifications (no id) require no response
    if !has_id || method.starts_with("notifications/") {
        return None;
    }

    match method {
        "initialize" => Some(format!(
            r#"{{"jsonrpc":"2.0","id":{id_json},"result":{{"protocolVersion":"2024-11-05","capabilities":{{"tools":{{}},"prompts":{{}}}},"serverInfo":{{"name":"rulen","version":"{}"}}}}}}"#,
            env!("CARGO_PKG_VERSION")
        )),
        "ping" => Some(format!(r#"{{"jsonrpc":"2.0","id":{id_json},"result":{{}}}}"#)),
        "tools/list" => Some(format!(
            r#"{{"jsonrpc":"2.0","id":{id_json},"result":{TOOLS_LIST_JSON}}}"#
        )),
        "prompts/list" => Some(format!(
            r#"{{"jsonrpc":"2.0","id":{id_json},"result":{{"prompts":[{{"name":"rulen_syntax_guide","description":"Compact ~250-token Rulen DSL syntax cheat sheet for first-shot diagram generation."}}]}}}}"#
        )),
        "prompts/get" => Some(format!(
            r#"{{"jsonrpc":"2.0","id":{id_json},"result":{{"description":"Rulen DSL Quick Sheet","messages":[{{"role":"user","content":{{"type":"text","text":{}}}}}]}}}}"#,
            escape_json_str(SYNTAX_GUIDE)
        )),
        "tools/call" => {
            let params = req.get("params");
            let name = params
                .and_then(|p| p.get("name"))
                .and_then(Json::as_str)
                .unwrap_or("");
            let args = params.and_then(|p| p.get("arguments"));
            let (content_json, is_err) = dispatch_tool(name, args);
            Some(format!(
                r#"{{"jsonrpc":"2.0","id":{id_json},"result":{{"content":{content_json},"isError":{is_err}}}}}"#
            ))
        }
        _ => Some(format!(
            r#"{{"jsonrpc":"2.0","id":{id_json},"error":{{"code":-32601,"message":{}}}}}"#,
            escape_json_str(&format!("unknown method: {method}"))
        )),
    }
}

fn write_output_creating_parents(path: &str, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = Path::new(path).parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed creating parent dir for {path}: {e}"))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("failed writing {path}: {e}"))
}

fn text_content(text: &str) -> String {
    format!(r#"[{{"type":"text","text":{}}}]"#, escape_json_str(text))
}

fn dispatch_tool(name: &str, args: Option<&Json>) -> (String, bool) {
    match name {
        "render_diagram" => {
            let Some(source) = args.and_then(|a| a.get("source")).and_then(Json::as_str) else {
                return (text_content("missing required argument 'source'"), true);
            };
            let mut diag = match parse(source) {
                Ok(d) => d,
                Err(e) => return (text_content(&format!("parse error: {e}")), true),
            };
            if args
                .and_then(|a| a.get("sketch"))
                .and_then(Json::as_bool)
                .unwrap_or(false)
            {
                diag.sketch = true;
            }
            if args
                .and_then(|a| a.get("legend"))
                .and_then(Json::as_bool)
                .unwrap_or(false)
            {
                diag.legend = true;
            }
            let format = args
                .and_then(|a| a.get("format"))
                .and_then(Json::as_str)
                .unwrap_or("svg");
            let theme_name = args
                .and_then(|a| a.get("theme"))
                .and_then(Json::as_str)
                .or(diag.theme.as_deref())
                .unwrap_or("linear-dark");
            let autofix = args
                .and_then(|a| a.get("autofix"))
                .and_then(Json::as_bool)
                .unwrap_or(true);
            let scale = args
                .and_then(|a| a.get("scale"))
                .and_then(Json::as_f64)
                .unwrap_or(1.5);
            let output_path = args
                .and_then(|a| a.get("output_path"))
                .and_then(Json::as_str);

            let (scene, eval) = if autofix {
                let (s, e, _) = layout_autofix(&diag, 12);
                (s, e)
            } else {
                let s = layout(&diag, 0);
                let e = evaluate_scene(&s);
                (s, e)
            };
            let theme = Theme::by_name(theme_name);

            match format {
                "png" => {
                    let bytes = render_png(&scene, &theme, scale);
                    let mut saved_field = String::new();
                    if let Some(path) = output_path {
                        if let Err(e) = write_output_creating_parents(path, &bytes) {
                            return (text_content(&e), true);
                        }
                        saved_field = format!(r#","path":{}"#, escape_json_str(path));
                    }
                    let meta = format!(
                        r#"{{"ok":true,"format":"png"{saved_field},"bytes":{},"eval":{}}}"#,
                        bytes.len(),
                        eval_to_json(&eval)
                    );
                    let b64 = encode_base64(&bytes);
                    // Return BOTH structured eval JSON text AND native MCP multimodal PNG image block!
                    (
                        format!(
                            r#"[{{"type":"text","text":{}}},{{"type":"image","data":"{b64}","mimeType":"image/png"}}]"#,
                            escape_json_str(&meta)
                        ),
                        false,
                    )
                }
                "html" => {
                    let out = render_html(&scene, &theme);
                    if let Some(path) = output_path {
                        if let Err(e) = write_output_creating_parents(path, out.as_bytes()) {
                            return (text_content(&e), true);
                        }
                        return (
                            text_content(&format!(
                                r#"{{"ok":true,"format":"html","path":{},"bytes":{},"eval":{}}}"#,
                                escape_json_str(path),
                                out.len(),
                                eval_to_json(&eval)
                            )),
                            false,
                        );
                    }
                    (text_content(&out), false)
                }
                "unicode" => {
                    let out = render_unicode(&scene);
                    if let Some(path) = output_path
                        && let Err(e) = write_output_creating_parents(path, out.as_bytes())
                    {
                        return (text_content(&e), true);
                    }
                    (text_content(&out), false)
                }
                "ascii" => {
                    let out = render_ascii(&scene);
                    if let Some(path) = output_path
                        && let Err(e) = write_output_creating_parents(path, out.as_bytes())
                    {
                        return (text_content(&e), true);
                    }
                    (text_content(&out), false)
                }
                _ => {
                    let out = render_svg(&scene, &theme);
                    if let Some(path) = output_path {
                        if let Err(e) = write_output_creating_parents(path, out.as_bytes()) {
                            return (text_content(&e), true);
                        }
                        return (
                            text_content(&format!(
                                r#"{{"ok":true,"format":"svg","path":{},"bytes":{},"eval":{}}}"#,
                                escape_json_str(path),
                                out.len(),
                                eval_to_json(&eval)
                            )),
                            false,
                        );
                    }
                    (text_content(&out), false)
                }
            }
        }
        "eval_layout" => {
            let Some(source) = args.and_then(|a| a.get("source")).and_then(Json::as_str) else {
                return (text_content("missing required argument 'source'"), true);
            };
            let mut diag = match parse(source) {
                Ok(d) => d,
                Err(e) => return (text_content(&format!("parse error: {e}")), true),
            };
            if args
                .and_then(|a| a.get("sketch"))
                .and_then(Json::as_bool)
                .unwrap_or(false)
            {
                diag.sketch = true;
            }
            if args
                .and_then(|a| a.get("legend"))
                .and_then(Json::as_bool)
                .unwrap_or(false)
            {
                diag.legend = true;
            }
            let autofix = args
                .and_then(|a| a.get("autofix"))
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let seeds = args
                .and_then(|a| a.get("seeds"))
                .and_then(Json::as_f64)
                .map(|n| n.max(1.0) as u64)
                .unwrap_or(12);
            if autofix {
                let (_, best, base) = layout_autofix(&diag, seeds);
                (
                    text_content(&format!(
                        r#"{{"baseline":{},"optimized":{}}}"#,
                        eval_to_json(&base),
                        eval_to_json(&best)
                    )),
                    false,
                )
            } else {
                let scene = layout(&diag, 0);
                let ev = evaluate_scene(&scene);
                (text_content(&eval_to_json(&ev)), false)
            }
        }
        "convert_mermaid" => {
            let Some(source) = args.and_then(|a| a.get("source")).and_then(Json::as_str) else {
                return (text_content("missing required argument 'source'"), true);
            };
            match parse(source) {
                Ok(d) => (text_content(&to_rulen_dsl(&d)), false),
                Err(e) => (text_content(&format!("parse error: {e}")), true),
            }
        }
        "list_capabilities" => {
            let themes: Vec<String> = Theme::all_names()
                .iter()
                .map(|s| escape_json_str(s))
                .collect();
            let icons: Vec<String> = all_icon_names()
                .iter()
                .map(|s| escape_json_str(s))
                .collect();
            (
                text_content(&format!(
                    r#"{{"diagrams":["arch","flow","sequence","state","er","grid","class","timeline","gantt","mindmap","pie","quadrant"],"inputs":["rulen","mermaid","dot","json"],"themes":[{}],"icons":[{}],"formats":["svg","png","html","unicode","ascii"],"features":["autofix","sketch","autonumber","legend","multimodal_png"],"syntax_guide":{}}}"#,
                    themes.join(","),
                    icons.join(","),
                    escape_json_str(SYNTAX_GUIDE)
                )),
                false,
            )
        }
        other => (text_content(&format!("unknown tool: {other}")), true),
    }
}

/// Zero-dependency pure-Rust Base64 encoder for MCP multimodal `image/png` blocks.
pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn eval_to_json(ev: &LayoutEval) -> String {
    let notes: Vec<String> = ev.notes.iter().map(|n| escape_json_str(n)).collect();
    format!(
        r#"{{"score":{:.1},"edge_crossings":{},"node_overlaps":{},"label_overlaps":{},"edge_node_crossings":{},"bend_count":{},"total_edge_length":{:.0},"avg_edge_length":{:.0},"width":{:.0},"height":{:.0},"aspect_ratio":{:.2},"seed":{},"notes":[{}]}}"#,
        ev.score,
        ev.edge_crossings,
        ev.node_overlaps,
        ev.label_overlaps,
        ev.edge_node_crossings,
        ev.bend_count,
        ev.total_edge_length,
        ev.avg_edge_length,
        ev.width,
        ev.height,
        ev.aspect_ratio,
        ev.seed,
        notes.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_schema_is_strictly_under_1000_tokens() {
        // Conservative token bound: chars / 3.5 (even tighter than GPT/Claude ~4 chars/token)
        let est_tokens = (TOOLS_LIST_JSON.len() as f64) / 3.5;
        assert!(
            est_tokens < 1000.0,
            "MCP tools/list schema too large: ~{est_tokens:.0} tokens ({} bytes)",
            TOOLS_LIST_JSON.len()
        );
    }

    #[test]
    fn mcp_jsonrpc_round_trip() {
        let init = handle_jsonrpc_message(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#).unwrap();
        assert!(init.contains("\"rulen\""));

        let list = handle_jsonrpc_message(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).unwrap();
        assert!(list.contains("render_diagram"));

        let call = handle_jsonrpc_message(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"eval_layout","arguments":{"source":"```rulen\na -> b: \"hello\"\n```","autofix":true}}}"#,
        )
        .unwrap();
        assert!(call.contains("\"isError\":false"));
        assert!(call.contains("score"));

        // Verify multimodal MCP `type: "image"` Base64 PNG output (PNG magic `iVBORw0KGgo`)
        let png_call = handle_jsonrpc_message(
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"render_diagram","arguments":{"source":"a -> b: \"ping\"","format":"png","scale":1.0}}}"#,
        )
        .unwrap();
        assert!(png_call.contains("\"type\":\"image\""));
        assert!(png_call.contains("\"mimeType\":\"image/png\""));
        assert!(png_call.contains("iVBORw0KGgo"));

        // Verify MCP prompt cheat sheet
        let prompt = handle_jsonrpc_message(
            r#"{"jsonrpc":"2.0","id":5,"method":"prompts/get","params":{"name":"rulen_syntax_guide"}}"#,
        )
        .unwrap();
        assert!(prompt.contains("rulen DSL Quick Sheet"));
    }
}
