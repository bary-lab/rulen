//! Slim AI-Native MCP stdio server (`< 1,000` schema tokens) for `rulen`.

pub mod json;

use std::io::{self, BufRead, BufReader, Write};

use rulen_ast::LayoutEval;
use rulen_layout::{evaluate_scene, layout, layout_autofix};
use rulen_parse::{parse, to_rulen_dsl};
use rulen_render::{render_ascii, render_html, render_png, render_svg, render_unicode};
use rulen_theme::{icons::all_icon_names, Theme};

use crate::json::{escape_json_str, parse_json, Json};

/// Compact MCP `tools/list` schema JSON (strictly < 1,000 tokens!).
pub const TOOLS_LIST_JSON: &str = r#"{"tools":[{"name":"render_diagram","description":"Render Rulen DSL or Mermaid diagram to SVG, PNG, HTML, Unicode, or ASCII with optional multi-seed layout autofix and sketch mode.","inputSchema":{"type":"object","properties":{"source":{"type":"string","description":"Rulen DSL or Mermaid source"},"format":{"type":"string","enum":["svg","png","html","unicode","ascii"]},"theme":{"type":"string","enum":["linear-dark","stripe-light","blueprint","notion","nord","vercel-mono"]},"autofix":{"type":"boolean"},"sketch":{"type":"boolean"},"scale":{"type":"number"},"output_path":{"type":"string","description":"Optional file path to save output"}},"required":["source"]}},{"name":"eval_layout","description":"Score diagram layout quality (crossings, overlaps, edge length, aspect ratio) and optionally optimize across seeds.","inputSchema":{"type":"object","properties":{"source":{"type":"string"},"autofix":{"type":"boolean"},"seeds":{"type":"integer"}},"required":["source"]}},{"name":"convert_mermaid","description":"Convert Mermaid flowchart/sequence/state/er source to native Rulen DSL.","inputSchema":{"type":"object","properties":{"source":{"type":"string"}},"required":["source"]}},{"name":"list_capabilities","description":"List available themes, diagram types, shapes, and built-in vector icons.","inputSchema":{"type":"object","properties":{}}}]}"#;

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

        let (payload, use_content_length) = if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
            let len: usize = rest.trim().parse().unwrap_or(0);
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
            r#"{{"jsonrpc":"2.0","id":{id_json},"result":{{"protocolVersion":"2024-11-05","capabilities":{{"tools":{{}}}},"serverInfo":{{"name":"rulen","version":"{}"}}}}}}"#,
            env!("CARGO_PKG_VERSION")
        )),
        "ping" => Some(format!(r#"{{"jsonrpc":"2.0","id":{id_json},"result":{{}}}}"#)),
        "tools/list" => Some(format!(
            r#"{{"jsonrpc":"2.0","id":{id_json},"result":{TOOLS_LIST_JSON}}}"#
        )),
        "tools/call" => {
            let params = req.get("params");
            let name = params
                .and_then(|p| p.get("name"))
                .and_then(Json::as_str)
                .unwrap_or("");
            let args = params.and_then(|p| p.get("arguments"));
            let (text, is_err) = dispatch_tool(name, args);
            Some(format!(
                r#"{{"jsonrpc":"2.0","id":{id_json},"result":{{"content":[{{"type":"text","text":{}}}],"isError":{is_err}}}}}"#,
                escape_json_str(&text)
            ))
        }
        _ => Some(format!(
            r#"{{"jsonrpc":"2.0","id":{id_json},"error":{{"code":-32601,"message":{}}}}}"#,
            escape_json_str(&format!("unknown method: {method}"))
        )),
    }
}

fn dispatch_tool(name: &str, args: Option<&Json>) -> (String, bool) {
    match name {
        "render_diagram" => {
            let Some(source) = args.and_then(|a| a.get("source")).and_then(Json::as_str) else {
                return ("missing required argument 'source'".to_string(), true);
            };
            let mut diag = match parse(source) {
                Ok(d) => d,
                Err(e) => return (format!("parse error: {e}"), true),
            };
            if args
                .and_then(|a| a.get("sketch"))
                .and_then(Json::as_bool)
                .unwrap_or(false)
            {
                diag.sketch = true;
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
                .unwrap_or(2.0);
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
                    if let Some(path) = output_path {
                        if let Err(e) = std::fs::write(path, &bytes) {
                            return (format!("failed writing {path}: {e}"), true);
                        }
                        (
                            format!(
                                r#"{{"ok":true,"format":"png","path":{},"bytes":{},"eval":{}}}"#,
                                escape_json_str(path),
                                bytes.len(),
                                eval_to_json(&eval)
                            ),
                            false,
                        )
                    } else {
                        (
                            format!(
                                r#"{{"ok":true,"format":"png","bytes":{},"note":"pass output_path to save PNG file","eval":{}}}"#,
                                bytes.len(),
                                eval_to_json(&eval)
                            ),
                            false,
                        )
                    }
                }
                "html" => {
                    let out = render_html(&scene, &theme);
                    if let Some(path) = output_path {
                        if let Err(e) = std::fs::write(path, &out) {
                            return (format!("failed writing {path}: {e}"), true);
                        }
                        return (
                            format!(
                                r#"{{"ok":true,"format":"html","path":{},"bytes":{},"eval":{}}}"#,
                                escape_json_str(path),
                                out.len(),
                                eval_to_json(&eval)
                            ),
                            false,
                        );
                    }
                    (out, false)
                }
                "unicode" => {
                    let out = render_unicode(&scene);
                    if let Some(path) = output_path
                        && let Err(e) = std::fs::write(path, &out)
                    {
                        return (format!("failed writing {path}: {e}"), true);
                    }
                    (out, false)
                }
                "ascii" => {
                    let out = render_ascii(&scene);
                    if let Some(path) = output_path
                        && let Err(e) = std::fs::write(path, &out)
                    {
                        return (format!("failed writing {path}: {e}"), true);
                    }
                    (out, false)
                }
                _ => {
                    let out = render_svg(&scene, &theme);
                    if let Some(path) = output_path {
                        if let Err(e) = std::fs::write(path, &out) {
                            return (format!("failed writing {path}: {e}"), true);
                        }
                        return (
                            format!(
                                r#"{{"ok":true,"format":"svg","path":{},"bytes":{},"eval":{}}}"#,
                                escape_json_str(path),
                                out.len(),
                                eval_to_json(&eval)
                            ),
                            false,
                        );
                    }
                    (out, false)
                }
            }
        }
        "eval_layout" => {
            let Some(source) = args.and_then(|a| a.get("source")).and_then(Json::as_str) else {
                return ("missing required argument 'source'".to_string(), true);
            };
            let mut diag = match parse(source) {
                Ok(d) => d,
                Err(e) => return (format!("parse error: {e}"), true),
            };
            if args
                .and_then(|a| a.get("sketch"))
                .and_then(Json::as_bool)
                .unwrap_or(false)
            {
                diag.sketch = true;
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
                    format!(
                        r#"{{"baseline":{},"optimized":{}}}"#,
                        eval_to_json(&base),
                        eval_to_json(&best)
                    ),
                    false,
                )
            } else {
                let scene = layout(&diag, 0);
                let ev = evaluate_scene(&scene);
                (eval_to_json(&ev), false)
            }
        }
        "convert_mermaid" => {
            let Some(source) = args.and_then(|a| a.get("source")).and_then(Json::as_str) else {
                return ("missing required argument 'source'".to_string(), true);
            };
            match parse(source) {
                Ok(d) => (to_rulen_dsl(&d), false),
                Err(e) => (format!("parse error: {e}"), true),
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
                format!(
                    r#"{{"diagrams":["flow","sequence","state","er","grid"],"themes":[{}],"icons":[{}],"formats":["svg","png","unicode","ascii"]}}"#,
                    themes.join(","),
                    icons.join(",")
                ),
                false,
            )
        }
        other => (format!("unknown tool: {other}"), true),
    }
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
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"eval_layout","arguments":{"source":"a -> b: \"hello\"","autofix":true}}}"#,
        )
        .unwrap();
        assert!(call.contains("\"isError\":false"));
        assert!(call.contains("score"));
    }
}
