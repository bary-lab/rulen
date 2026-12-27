//! End-to-end live binary tests for `rulen` CLI and slim MCP stdio server.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_rulen")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn all_flagship_diagrams_have_zero_overlaps_and_zero_edge_node_hits() {
    let root = repo_root();
    let files = [
        "examples/01_cloud_microservices.rulen",
        "examples/02_multi_agent_mcp_sequence.rulen",
        "examples/03_gpu_raytracing_pipeline.rulen",
        "examples/04_ecommerce_er.rulen",
        "examples/05_raft_consensus_fsm.rulen",
        "examples/06_layered_system_architecture.rulen",
        "examples/07_mermaid_compat.mmd",
        "examples/08_llm_inference_cluster.rulen",
        "examples/09_whiteboard_sketch_demo.rulen",
        "examples/10_uml_class_architecture.mmd",
        "examples/11_json_graph_agent.json",
        "bench/microservices.dot",
        "examples/12_mermaid_github_styled.mmd",
        "examples/13_product_roadmap_gantt.mmd",
        "examples/14_architecture_timeline.mmd",
        "examples/15_ai_platform_mindmap.mmd",
        "examples/17_mermaid_quadrant.mmd",
        "examples/18_mermaid_pie.mmd",
    ];

    for rel in files {
        let path = rel.split('/').fold(root.clone(), |acc, seg| acc.join(seg));
        let out = Command::new(bin_path())
            .arg("eval")
            .arg(&path)
            .args(["--autofix", "--json"])
            .output()
            .expect("spawn rulen eval");
        assert!(
            out.status.success(),
            "rulen eval failed on {rel}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout);
        let parsed = rulen_mcp::json::parse_json(&text).expect("valid eval json");
        let opt = parsed.get("optimized").expect("optimized key");
        assert_eq!(
            opt.get("node_overlaps").and_then(|v| v.as_f64()),
            Some(0.0),
            "{rel} has node overlaps: {text}"
        );
        assert_eq!(
            opt.get("label_overlaps").and_then(|v| v.as_f64()),
            Some(0.0),
            "{rel} has label overlaps: {text}"
        );
        assert_eq!(
            opt.get("edge_node_crossings").and_then(|v| v.as_f64()),
            Some(0.0),
            "{rel} has edge-through-node hits: {text}"
        );
    }
}

#[test]
fn live_mcp_stdio_pipe_round_trip_and_token_budget() {
    let mut child = Command::new(bin_path())
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rulen mcp");

    {
        let stdin = child.stdin.as_mut().expect("stdin");
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list"}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"render_diagram","arguments":{{"source":"a -> b: \"ping\"","format":"svg","autofix":true}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"convert_mermaid","arguments":{{"source":"flowchart LR\n  A[Start] --> B[End]"}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{{"name":"list_capabilities","arguments":{{}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{{"name":"render_diagram","arguments":{{"source":"```dot\ndigraph G {{ a -> b [label=\"hi\"]; }}\n```","format":"png","scale":1.0,"legend":true}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":7,"method":"prompts/get","params":{{"name":"rulen_syntax_guide"}}}}"#
        )
        .unwrap();
    }

    let output = child.wait_with_output().expect("mcp wait");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let lines: Vec<&str> = stdout.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 7, "expected 7 JSON-RPC replies, got: {stdout}");

    assert!(lines[0].contains("\"protocolVersion\""));
    assert!(lines[1].contains("\"render_diagram\""));
    assert!(
        (lines[1].len() as f64) / 3.5 < 1000.0,
        "tools/list response exceeded 1000-token budget: {} bytes",
        lines[1].len()
    );
    assert!(lines[2].contains("<svg") && lines[2].contains("\"isError\":false"));
    assert!(lines[3].contains("A -> B") && lines[3].contains("\"isError\":false"));
    assert!(lines[4].contains("linear-dark") && lines[4].contains("html") && lines[4].contains("syntax_guide") && lines[4].contains("\"isError\":false"));
    // Multimodal Base64 PNG block returned directly for Vision agents!
    assert!(lines[5].contains("\"type\":\"image\"") && lines[5].contains("iVBORw0KGgo") && lines[5].contains("\"isError\":false"));
    assert!(lines[6].contains("rulen DSL Quick Sheet"));
}

#[test]
fn cli_renders_svg_html_unicode_ascii_and_stdout_png_from_stdin() {
    let src = "diagram: flow\nlegend: auto\na: \"Edge\" [icon=globe]\nb: \"Core\" [icon=server]\na -> b: \"TLS\"\n";

    for fmt in ["svg", "html", "unicode", "ascii", "png"] {
        let mut child = Command::new(bin_path())
            .args(["render", "-", "--format", fmt, "--theme", "vercel-mono", "--sketch", "--scale", "1.0", "-o", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn render");
        child.stdin.as_mut().unwrap().write_all(src.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "format {fmt} failed");
        if fmt == "png" {
            assert!(out.stdout.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]), "invalid stdout PNG");
            continue;
        }
        let s = String::from_utf8(out.stdout).unwrap();
        if fmt == "svg" {
            assert!(s.starts_with("<svg") && s.contains("id=\"legend\""));
        } else if fmt == "html" {
            assert!(s.starts_with("<!DOCTYPE html>") && s.contains("<svg"));
        } else if fmt == "ascii" {
            assert!(s.is_ascii() && s.contains("Edge") && s.contains("Core"));
        } else {
            assert!(s.contains('╭') && s.contains("Edge"));
        }
    }

    // Verify `rulen guide` prints compact AI cheat sheet
    let guide = Command::new(bin_path()).arg("guide").output().expect("rulen guide");
    assert!(guide.status.success());
    let gtxt = String::from_utf8(guide.stdout).unwrap();
    assert!(gtxt.contains("rulen DSL Quick Sheet") && gtxt.len() < 1600);
}

#[test]
fn cli_handles_crlf_input_nested_temp_output_and_version_flag() {
    let ver = Command::new(bin_path()).arg("--version").output().expect("rulen --version");
    assert!(ver.status.success());
    let vtxt = String::from_utf8(ver.stdout).unwrap();
    assert_eq!(vtxt.trim(), format!("rulen {}", env!("CARGO_PKG_VERSION")));

    let base = std::env::temp_dir().join(format!("rulen-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let in_file = base.join("input_crlf.mmd");
    let out_svg = base.join("nested").join("deep").join("diagram.svg");
    let out_png = base.join("nested").join("deep").join("diagram.png");

    std::fs::create_dir_all(&base).expect("create temp base");
    let crlf_mmd = "flowchart LR\r\n  A[客户端 🚀] -->|TLS| B[(数据库 💾)]\r\n";
    std::fs::write(&in_file, crlf_mmd).expect("write crlf input");

    let svg_run = Command::new(bin_path())
        .arg("render")
        .arg(&in_file)
        .arg("-o")
        .arg(&out_svg)
        .output()
        .expect("render svg to nested temp dir");
    assert!(
        svg_run.status.success(),
        "render svg failed: {}",
        String::from_utf8_lossy(&svg_run.stderr)
    );
    let svg_text = std::fs::read_to_string(&out_svg).expect("read svg output");
    assert!(svg_text.starts_with("<svg") && svg_text.contains("客户端") && svg_text.contains("数据库"));

    let png_run = Command::new(bin_path())
        .arg("render")
        .arg(&in_file)
        .args(["--scale", "1.0", "-o"])
        .arg(&out_png)
        .output()
        .expect("render png to nested temp dir");
    assert!(
        png_run.status.success(),
        "render png failed: {}",
        String::from_utf8_lossy(&png_run.stderr)
    );
    let png_bytes = std::fs::read(&out_png).expect("read png output");
    assert!(png_bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));
    assert!(png_bytes.ends_with(b"IEND\xAE\x42\x60\x82"));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn cli_extract_markdown_multi_dialect_resilient_batch_and_manifest() {
    let base = std::env::temp_dir().join(format!("rulen_extract_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("create temp dir");

    let md_path = base.join("architecture_spec.md");
    let svg_dir = base.join("out_svg");
    let png_dir = base.join("out_png");

    let md = r#"# Platform Spec

## Capability Mindmap
```mermaid
mindmap
  root((Core AI))
    (Serving)
      [vLLM]
    (Safety)
      ))Guardrails((
```

## Non-Diagram Code (must be ignored)
```rust
fn main() { println!("ignore me"); }
```

## Legacy Service Graph
```dot
digraph G {
  rankdir=LR;
  gateway -> billing -> postgres;
}
```

## Native Service Topology
```rulen
diagram: arch
direction: LR
title: "Native Rulen Block"
a: "Client" [shape=pill, tone=info]
b: "Server" [icon=server, tone=primary]
a -> b: "HTTPS"
```

## Intentionally Broken Block (must NOT abort batch)
```rulen
group broken "Unclosed Group" {
  orphan: "Oops"
```
"#;
    std::fs::write(&md_path, md).expect("write markdown");

    // 1. Extract as SVG with JSON manifest on stdout
    let out_svg = Command::new(bin_path())
        .arg("extract")
        .arg(&md_path)
        .args(["--out"])
        .arg(&svg_dir)
        .args(["--format", "svg", "--theme", "linear-dark", "--manifest", "json"])
        .output()
        .expect("run rulen extract svg");
    assert!(
        out_svg.status.success(),
        "rulen extract svg failed: {}",
        String::from_utf8_lossy(&out_svg.stderr)
    );
    let manifest_str = String::from_utf8_lossy(&out_svg.stdout);
    let manifest = rulen_mcp::json::parse_json(&manifest_str)
        .unwrap_or_else(|e| panic!("invalid manifest JSON ({e}): {manifest_str}"));
    assert_eq!(manifest.get("total").and_then(|v| v.as_f64()), Some(4.0));
    assert_eq!(manifest.get("succeeded").and_then(|v| v.as_f64()), Some(3.0));
    assert_eq!(manifest.get("failed").and_then(|v| v.as_f64()), Some(1.0));
    assert!(svg_dir.join("manifest.json").exists());

    // Verify all 3 successful SVG files exist & are valid SVGs
    let diagrams = match manifest.get("diagrams") {
        Some(rulen_mcp::json::Json::Arr(arr)) => arr,
        other => panic!("expected diagrams array, got {other:?}"),
    };
    assert_eq!(diagrams.len(), 4);
    assert_eq!(diagrams[0].get("dialect").and_then(|v| v.as_str()), Some("mermaid"));
    assert_eq!(diagrams[0].get("kind").and_then(|v| v.as_str()), Some("mindmap"));
    assert_eq!(diagrams[1].get("dialect").and_then(|v| v.as_str()), Some("dot"));
    assert_eq!(diagrams[2].get("dialect").and_then(|v| v.as_str()), Some("rulen"));
    assert_eq!(diagrams[3].get("status").and_then(|v| v.as_str()), Some("error"));
    assert!(diagrams[3].get("error").and_then(|v| v.as_str()).is_some());
    for entry in &diagrams[..3] {
        assert_eq!(entry.get("status").and_then(|v| v.as_str()), Some("ok"));
        let p = entry.get("output").and_then(|v| v.as_str()).expect("output path");
        let svg_text = std::fs::read_to_string(p).expect("read extracted svg");
        assert!(svg_text.starts_with("<svg") && svg_text.contains("</svg>"));
    }

    // 2. Extract as PNG with JSON manifest
    let out_png = Command::new(bin_path())
        .arg("extract")
        .arg(&md_path)
        .args(["--out"])
        .arg(&png_dir)
        .args(["--format", "png", "--scale", "1.0", "--manifest", "json"])
        .output()
        .expect("run rulen extract png");
    assert!(out_png.status.success());
    let png_manifest = rulen_mcp::json::parse_json(&String::from_utf8_lossy(&out_png.stdout))
        .expect("valid png manifest");
    assert_eq!(png_manifest.get("succeeded").and_then(|v| v.as_f64()), Some(3.0));
    if let Some(rulen_mcp::json::Json::Arr(arr)) = png_manifest.get("diagrams") {
        for entry in &arr[..3] {
            let p = entry.get("output").and_then(|v| v.as_str()).expect("png output");
            let bytes = std::fs::read(p).expect("read extracted png");
            assert!(bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));
        }
    }

    let _ = std::fs::remove_dir_all(&base);
}

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn http_request(port: u16, method: &str, path: &str, body: Option<&str>) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect to rulen serve");
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let payload = body.unwrap_or("");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    stream.write_all(req.as_bytes()).expect("write request");
    stream.flush().expect("flush request");

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).expect("read response");
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("HTTP header separator");
    let hdr = String::from_utf8_lossy(&raw[..split]);
    let status: u16 = hdr
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (status, raw[split + 4..].to_vec())
}

#[test]
fn cli_serve_port_zero_live_studio_http_api_and_hot_reload() {
    let base = std::env::temp_dir().join(format!("rulen_serve_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("create temp dir");
    let file_path = base.join("live_demo.rulen");
    std::fs::write(
        &file_path,
        "a: \"Client\"\nb: \"Server\"\na -> b: \"TLS\"\n",
    )
    .expect("write initial diagram");

    let mut child = Command::new(bin_path())
        .arg("serve")
        .arg(&file_path)
        .args(["--port", "0"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rulen serve --port 0");

    let stdout = child.stdout.take().expect("capture stdout");
    let _guard = ChildGuard(child);

    let mut reader = BufReader::new(stdout);
    let mut first_line = String::new();
    reader
        .read_line(&mut first_line)
        .expect("read listening URL line");
    let port: u16 = first_line
        .trim()
        .rsplit(':')
        .next()
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("failed parsing port from: {first_line:?}"));
    assert!(port > 0, "expected ephemeral port > 0");

    // 1. GET / serves split-pane Studio HTML5 page
    let (st, html_bytes) = http_request(port, "GET", "/", None);
    assert_eq!(st, 200);
    let html = String::from_utf8_lossy(&html_bytes);
    assert!(html.contains("<!DOCTYPE html>") && html.contains("Live Studio"));
    assert!(html.contains("linear-dark") && html.contains("HD PNG"));

    // 2. GET /api/health
    let (st, health_bytes) = http_request(port, "GET", "/api/health", None);
    assert_eq!(st, 200);
    let health = rulen_mcp::json::parse_json(&String::from_utf8_lossy(&health_bytes))
        .expect("valid health json");
    assert_eq!(health.get("status").and_then(|v| v.as_str()), Some("ok"));
    assert_eq!(health.get("has_file").and_then(|v| v.as_bool()), Some(true));

    // 3. GET /api/file loads watched file source
    let (st, file_bytes) = http_request(port, "GET", "/api/file", None);
    assert_eq!(st, 200);
    let fj = rulen_mcp::json::parse_json(&String::from_utf8_lossy(&file_bytes))
        .expect("valid file json");
    assert_eq!(fj.get("changed").and_then(|v| v.as_bool()), Some(true));
    assert!(fj
        .get("source")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .contains("Client"));
    let old_mtime = fj.get("mtime").and_then(|v| v.as_f64()).unwrap_or(0.0) as u64;

    // 4. POST /api/render with Mermaid mindmap + sketch toggle
    let render_req = r#"{"source":"mindmap\n  root((Studio))\n    (Fast)\n    (Clean)\n","theme":"nord","sketch":true,"autofix":true}"#;
    let (st, r_bytes) = http_request(port, "POST", "/api/render", Some(render_req));
    assert_eq!(st, 200);
    let rj = rulen_mcp::json::parse_json(&String::from_utf8_lossy(&r_bytes))
        .expect("valid render json");
    assert_eq!(rj.get("ok").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(rj.get("dialect").and_then(|v| v.as_str()), Some("mermaid"));
    assert_eq!(rj.get("kind").and_then(|v| v.as_str()), Some("mindmap"));
    assert!(rj
        .get("svg")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .starts_with("<svg"));
    assert!(
        rj.get("eval")
            .and_then(|e| e.get("score"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
            >= 95.0
    );

    // 5. POST /api/render with syntax error returns ok:false cleanly
    let bad_req = r#"{"source":"group unclosed \"Bad\" {\n  x: \"A\"\n"}"#;
    let (st, bad_bytes) = http_request(port, "POST", "/api/render", Some(bad_req));
    assert_eq!(st, 200);
    let bj = rulen_mcp::json::parse_json(&String::from_utf8_lossy(&bad_bytes))
        .expect("valid error json");
    assert_eq!(bj.get("ok").and_then(|v| v.as_bool()), Some(false));
    assert!(bj.get("error").and_then(|v| v.as_str()).is_some());

    // 6. POST /api/export PNG and HTML5
    let png_req = r#"{"source":"a: \"API\"\nb: \"DB\"\na -> b\n","format":"png","scale":1.0}"#;
    let (st, png_bytes) = http_request(port, "POST", "/api/export", Some(png_req));
    assert_eq!(st, 200);
    assert!(png_bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));

    let html_req = r#"{"source":"a: \"API\"\nb: \"DB\"\na -> b\n","format":"html"}"#;
    let (st, exp_html) = http_request(port, "POST", "/api/export", Some(html_req));
    assert_eq!(st, 200);
    assert!(String::from_utf8_lossy(&exp_html).starts_with("<!DOCTYPE html>"));

    // 7. File-change hot reload check (sleep >1s for coarse 1s filesystem mtime compatibility)
    std::thread::sleep(Duration::from_millis(1100));
    std::fs::write(
        &file_path,
        "a: \"Client Updated\"\nb: \"Edge\"\na -> b: \"HTTP/3\"\n",
    )
    .expect("update watched file");
    let (st, reload_bytes) =
        http_request(port, "GET", &format!("/api/file?mtime={old_mtime}"), None);
    assert_eq!(st, 200);
    let rlj = rulen_mcp::json::parse_json(&String::from_utf8_lossy(&reload_bytes))
        .expect("valid reload json");
    assert_eq!(rlj.get("changed").and_then(|v| v.as_bool()), Some(true));
    assert!(rlj
        .get("source")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .contains("Client Updated"));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn cli_diff_cross_dialect_svg_png_html_and_json_report() {
    let root = repo_root();
    let v1 = root.join("examples").join("16_arch_v1.rulen");
    let v2 = root.join("examples").join("16_arch_v2.rulen");

    let base = std::env::temp_dir().join(format!("rulen_diff_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("create temp dir");
    let out_png = base.join("diff.png");
    let out_svg = base.join("diff.svg");
    let out_html = base.join("diff.html");

    // 1. Visual PNG + structured JSON diff report
    let run = Command::new(bin_path())
        .arg("diff")
        .arg(&v1)
        .arg(&v2)
        .args(["--scale", "1.0", "--json", "-o"])
        .arg(&out_png)
        .output()
        .expect("run rulen diff");
    assert!(
        run.status.success(),
        "rulen diff failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let json_text = String::from_utf8_lossy(&run.stdout);
    let parsed = rulen_mcp::json::parse_json(&json_text)
        .unwrap_or_else(|e| panic!("invalid diff JSON ({e}): {json_text}"));
    let sum = parsed.get("summary").expect("summary object");
    assert_eq!(sum.get("nodes_added").and_then(|v| v.as_f64()), Some(3.0));
    assert_eq!(sum.get("nodes_removed").and_then(|v| v.as_f64()), Some(1.0));
    assert_eq!(sum.get("nodes_modified").and_then(|v| v.as_f64()), Some(3.0));
    assert_eq!(sum.get("nodes_unchanged").and_then(|v| v.as_f64()), Some(1.0));
    assert_eq!(sum.get("edges_added").and_then(|v| v.as_f64()), Some(3.0));
    assert_eq!(sum.get("edges_removed").and_then(|v| v.as_f64()), Some(1.0));
    assert_eq!(sum.get("edges_modified").and_then(|v| v.as_f64()), Some(1.0));

    let png_bytes = std::fs::read(&out_png).expect("read diff png");
    assert!(png_bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));

    // 2. SVG + HTML diff output with automatic Diff Legend
    let run_svg = Command::new(bin_path())
        .arg("diff")
        .arg(&v1)
        .arg(&v2)
        .args(["--theme", "stripe-light", "-o"])
        .arg(&out_svg)
        .output()
        .expect("run rulen diff svg");
    assert!(run_svg.status.success());
    let svg = std::fs::read_to_string(&out_svg).expect("read diff svg");
    assert!(svg.starts_with("<svg") && svg.contains("+ Added") && svg.contains("- Removed"));

    // 3. Cross-dialect diff: Mermaid flowchart vs Rulen DSL -> HTML5
    let mmd_old = base.join("old.mmd");
    std::fs::write(&mmd_old, "flowchart LR\n  cli([Web & Mobile SDK]) --> gw[Old Proxy]\n")
        .expect("write mmd");
    let run_html = Command::new(bin_path())
        .arg("diff")
        .arg(&mmd_old)
        .arg(&v2)
        .arg("-o")
        .arg(&out_html)
        .output()
        .expect("run cross-dialect diff");
    assert!(run_html.status.success());
    let html = std::fs::read_to_string(&out_html).expect("read diff html");
    assert!(html.starts_with("<!DOCTYPE html>") && html.contains("<svg"));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn installer_scripts_exist_and_pass_syntax_smoke_check() {
    let root = repo_root();
    let sh_path = root.join("install.sh");
    let ps1_path = root.join("install.ps1");
    let sh_src = std::fs::read_to_string(&sh_path).expect("read install.sh");
    let ps1_src = std::fs::read_to_string(&ps1_path).expect("read install.ps1");

    assert!(sh_src.starts_with("#!/bin/sh"));
    assert!(sh_src.contains("bary-lab/rulen") && sh_src.contains("SHA256SUMS.txt"));
    assert!(sh_src.contains("--retry 3 --retry-delay 1"));
    assert!(ps1_src.contains("bary-lab/rulen") && ps1_src.contains("SHA256SUMS.txt"));
    assert!(ps1_src.contains("Get-FileHash"));

    #[cfg(unix)]
    {
        let out = Command::new("sh")
            .arg("-n")
            .arg(&sh_path)
            .output()
            .expect("run sh -n install.sh");
        assert!(
            out.status.success(),
            "sh -n install.sh failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn cli_from_sql_and_from_compose_svg_png_html_and_emit_rulen() {
    let root = repo_root();
    let sql_file = root.join("examples").join("19_saas_billing_schema.sql");
    let compose_file = root.join("examples").join("20_microservices_compose.yml");

    let base = std::env::temp_dir().join(format!("rulen_devops_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("create temp dir");

    let sql_png = base.join("schema.png");
    let sql_rulen = base.join("schema.rulen");
    let cmp_png = base.join("compose.png");
    let cmp_svg = base.join("compose.svg");
    let cmp_html = base.join("compose.html");
    let cmp_rulen = base.join("compose.rulen");

    // 1. from-sql -> PNG & .rulen + verify emitted DSL evaluates at >= 95/100 with 0 overlaps
    let r1 = Command::new(bin_path())
        .arg("from-sql")
        .arg(&sql_file)
        .args(["--scale", "1.0", "--title", "SaaS Schema", "-o"])
        .arg(&sql_png)
        .output()
        .expect("run rulen from-sql png");
    assert!(r1.status.success(), "from-sql png failed: {}", String::from_utf8_lossy(&r1.stderr));
    let bytes = std::fs::read(&sql_png).expect("read sql png");
    assert!(bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));

    let r2 = Command::new(bin_path())
        .arg("from-sql")
        .arg(&sql_file)
        .args(["--emit-rulen", "-o"])
        .arg(&sql_rulen)
        .output()
        .expect("run rulen from-sql emit-rulen");
    assert!(r2.status.success());
    let dsl_sql = std::fs::read_to_string(&sql_rulen).expect("read sql rulen");
    assert!(dsl_sql.contains("diagram: er") && dsl_sql.contains("organizations") && dsl_sql.contains("payments"));

    let ev_sql = Command::new(bin_path())
        .arg("eval")
        .arg(&sql_rulen)
        .args(["--autofix", "--json"])
        .output()
        .expect("eval emitted sql rulen");
    assert!(ev_sql.status.success());
    let j_sql = rulen_mcp::json::parse_json(&String::from_utf8_lossy(&ev_sql.stdout)).expect("valid json");
    let opt_sql = j_sql.get("optimized").expect("opt");
    assert!(opt_sql.get("score").and_then(|v| v.as_f64()).unwrap_or(0.0) >= 95.0);
    assert_eq!(opt_sql.get("node_overlaps").and_then(|v| v.as_f64()), Some(0.0));

    // 2. from-compose -> SVG, PNG, HTML5 & .rulen + verify >= 95/100 & 0 overlaps
    let c1 = Command::new(bin_path())
        .arg("from-compose")
        .arg(&compose_file)
        .args(["--scale", "1.0", "-o"])
        .arg(&cmp_png)
        .output()
        .expect("run rulen from-compose png");
    assert!(c1.status.success(), "from-compose png failed: {}", String::from_utf8_lossy(&c1.stderr));
    let cbytes = std::fs::read(&cmp_png).expect("read compose png");
    assert!(cbytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));

    let c2 = Command::new(bin_path())
        .arg("from-compose")
        .arg(&compose_file)
        .arg("-o")
        .arg(&cmp_svg)
        .output()
        .expect("run rulen from-compose svg");
    assert!(c2.status.success());
    let svg_txt = std::fs::read_to_string(&cmp_svg).expect("read compose svg");
    assert!(svg_txt.starts_with("<svg") && svg_txt.contains("postgres") && svg_txt.contains(":443 :80"));

    let c3 = Command::new(bin_path())
        .arg("from-compose")
        .arg(&compose_file)
        .arg("-o")
        .arg(&cmp_html)
        .output()
        .expect("run rulen from-compose html");
    assert!(c3.status.success());
    assert!(std::fs::read_to_string(&cmp_html).expect("html").starts_with("<!DOCTYPE html>"));

    let c4 = Command::new(bin_path())
        .arg("from-compose")
        .arg(&compose_file)
        .arg("-o")
        .arg(&cmp_rulen)
        .output()
        .expect("run rulen from-compose rulen");
    assert!(c4.status.success());
    let dsl_cmp = std::fs::read_to_string(&cmp_rulen).expect("read compose rulen");
    assert!(dsl_cmp.contains("group net_data") && dsl_cmp.contains("shape=cylinder"));

    let ev_cmp = Command::new(bin_path())
        .arg("eval")
        .arg(&cmp_rulen)
        .args(["--autofix", "--json"])
        .output()
        .expect("eval emitted compose rulen");
    assert!(ev_cmp.status.success());
    let j_cmp = rulen_mcp::json::parse_json(&String::from_utf8_lossy(&ev_cmp.stdout)).expect("valid json");
    let opt_cmp = j_cmp.get("optimized").expect("opt");
    assert!(opt_cmp.get("score").and_then(|v| v.as_f64()).unwrap_or(0.0) >= 95.0);
    assert_eq!(opt_cmp.get("node_overlaps").and_then(|v| v.as_f64()), Some(0.0));

    let _ = std::fs::remove_dir_all(&base);
}
