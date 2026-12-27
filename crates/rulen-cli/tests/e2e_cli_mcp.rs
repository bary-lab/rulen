//! End-to-end live binary tests for `rulen` CLI and slim MCP stdio server.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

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
