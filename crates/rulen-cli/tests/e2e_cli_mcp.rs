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
    ];

    for rel in files {
        let out = Command::new(bin_path())
            .args(["eval", root.join(rel).to_str().unwrap(), "--autofix", "--json"])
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
