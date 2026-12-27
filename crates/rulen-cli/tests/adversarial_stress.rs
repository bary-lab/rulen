//! Adversarial chaos, malformed-input fuzzing, multilingual/fontless degradation,
//! deep container nesting, and 200-node dense graph scale stress test suite for `rulen`.

use std::time::Instant;

use rulen_layout::{evaluate_scene, layout};
use rulen_mcp::handle_jsonrpc_message;
use rulen_parse::{parse, to_rulen_dsl};
use rulen_render::png::render_png_with_fonts;
use rulen_render::ttf::FontStack;
use rulen_render::{render_ascii, render_html, render_png, render_svg, render_unicode};
use rulen_theme::Theme;

fn assert_valid_png(png: &[u8], ctx: &str) {
    assert!(
        png.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]),
        "{ctx}: missing PNG signature"
    );
    assert!(
        png.ends_with(b"IEND\xAE\x42\x60\x82"),
        "{ctx}: missing PNG IEND trailer"
    );
    assert!(png.len() > 100, "{ctx}: PNG suspiciously tiny ({} B)", png.len());
}

fn assert_valid_svg(svg: &str, ctx: &str) {
    assert!(svg.starts_with("<svg"), "{ctx}: SVG missing opening tag");
    assert!(svg.trim_end().ends_with("</svg>"), "{ctx}: SVG missing closing tag");
    assert!(!svg.contains("NaN"), "{ctx}: SVG contains NaN");
    assert!(
        !svg.contains("=\"inf\"") && !svg.contains("=\"-inf\"") && !svg.contains("Infinity"),
        "{ctx}: SVG contains non-finite coordinate"
    );
}

fn assert_pipeline_survives_adversarial_input(src: &str, name: &str) {
    if let Ok(diag) = parse(src) {
        let scene = layout(&diag, 0);
        assert!(
            scene.width.is_finite()
                && scene.height.is_finite()
                && scene.width > 0.0
                && scene.height > 0.0,
            "{name}: non-finite scene bounds {}x{}",
            scene.width,
            scene.height
        );

        let theme = Theme::linear_dark();
        let svg = render_svg(&scene, &theme);
        assert_valid_svg(&svg, name);

        let png = render_png(&scene, &theme, 1.0);
        assert_valid_png(&png, name);

        let asc = render_ascii(&scene);
        assert!(asc.is_ascii(), "{name}: non-ASCII byte in ASCII output");

        let _ = render_unicode(&scene);
        let _ = render_html(&scene, &theme);
        let _ = to_rulen_dsl(&diag);
    }
}

#[test]
fn adversarial_malformed_mermaid_all_five_dialects() {
    let cases: &[(&str, &str)] = &[
        // Malformed flowchart: unclosed subgraphs, stray end, CJK/emoji bare IDs, broken brackets, quotes
        (
            "mmd_flow_unclosed_and_unicode_ids",
            "flowchart LR\r\n  前端 🚀 --> 后端 🔥\r\n  subgraph dup [Outer]\r\n    subgraph dup [Inner]\r\n      A[\"unclosed label --> B[(db\r\n      -->\r\n      C -->\r\n      --> D\r\n      style A fill:#zzzzzz,stroke:bad\r\n      classDef ghost\r\n      class A,B,Missing ghost\r\n",
        ),
        (
            "mmd_flow_extra_ends_and_empty_edges",
            "```mermaid\nflowchart TB\n  end\n  end\n  A & & B -->|a|b| C -.-> \n  subgraph\n  subgraph \"\"\n  end\n```",
        ),
        // Malformed sequenceDiagram: unbalanced blocks, unmatched deactivate, missing colons, CJK+emoji
        (
            "mmd_seq_unbalanced_blocks",
            "sequenceDiagram\n  autonumber\n  actor 用户 as 客户端 🚀\n  participant\n  end\n  else stray branch\n  and stray parallel\n  deactivate ghost\n  loop NeverClosed\n    alt NoEnd\n      用户->>服务: 请求 ⚡\n      服务-->>-用户\n      note over 用户, ghost: 缺少闭合\n      broken line without arrow\n",
        ),
        // Malformed stateDiagram-v2: unclosed composite states, duplicate IDs, stray braces, dangling arrows
        (
            "mmd_state_broken_composite",
            "stateDiagram-v2\n  }\n  direction INVALID\n  state S {\n    state S {\n      [*] --> Idle\n      Idle --> \n      --> [*]\n      : empty id\n      Active: 运行中 🔥\n",
        ),
        // Malformed erDiagram: unclosed entity, invalid cardinalities, stray tokens
        (
            "mmd_er_broken_entities_and_ops",
            "erDiagram\n  }\n  USER {\n    uuid\n    string name PK,FK,UK,BOGUS\n  ORDER ||--o{ : missing_rhs\n  A |x--y| B : bad_op\n  A -- B\n  LONELY_ENTITY {\n",
        ),
        // Malformed classDiagram: unclosed namespace/class, duplicate namespaces, broken stereotypes & methods
        (
            "mmd_class_broken_uml",
            "classDiagram\n  }\n  namespace Core {\n    namespace Core {\n      <<interface>>\n      <<unclosed\n      class Engine {\n        +fn(unclosed_args\n        -bare_member\n      A <|-- \n      <|.. B : orphan\n      : empty_class\n",
        ),
    ];

    for &(name, src) in cases {
        assert_pipeline_survives_adversarial_input(src, name);
    }
}

#[test]
fn adversarial_broken_graphviz_dot_inputs() {
    let cases: &[(&str, &str)] = &[
        (
            "dot_unclosed_braces_and_dangling_edges",
            "digraph Broken {\r\n  rankdir=LR;\r\n  a -> ; -> b;\r\n  subgraph cluster_dup {\r\n    subgraph cluster_dup {\r\n      c [label=\"节点\\中🚀\", shape=unknown, fillcolor=nothex];\r\n      c -- ;\r\n",
        ),
        (
            "dot_unterminated_string_and_comment",
            "digraph {\n  a [label=\"escaped \\中 and unterminated\n  /* unclosed block comment",
        ),
        (
            "dot_unclosed_html_label_and_garbage_attrs",
            "strict graph G {\n  x [===, , label=<<b>Unclosed HTML];\n  x -- y [dir=both, style=dashed+dotted];\n  }}}\n",
        ),
        (
            "dot_fenced_crlf",
            "\u{FEFF}```dot\r\ndigraph Fenced {\r\n  a [label=\"边缘\\n节点\"];\r\n  a -> b [label=\"gRPC\"];\r\n}\r\n```",
        ),
    ];

    for &(name, src) in cases {
        assert_pipeline_survives_adversarial_input(src, name);
    }

    // 80-level deep pathological DOT nesting must cleanly return Err without stack overflow
    let mut deep_dot = String::from("digraph Deep {\n");
    for i in 0..80 {
        deep_dot.push_str(&format!("subgraph cluster_{i} {{\n"));
    }
    deep_dot.push_str("a -> b;\n");
    for _ in 0..80 {
        deep_dot.push_str("}\n");
    }
    deep_dot.push_str("}\n");
    assert!(
        parse(&deep_dot).is_err(),
        "80-deep DOT nesting should return clean ParseError instead of overflowing stack"
    );
}

#[test]
fn adversarial_invalid_and_cyclic_json_ir() {
    // 1. Invalid / malformed JSON inputs must return Err cleanly (zero panics)
    let invalid_cases = [
        r#"{"nodes": [{"id": "a""#,
        r#"{"nodes": [}"#,
        r#"{"nodes": []} trailing }"#,
        r#"{"title": "unterminated"#,
        r#"{"nodes": [{"id": "a", "span": 1e9999}]}"#,
        r#"{123: "bad key"}"#,
        r#"{"a": nul}"#,
    ];
    for (i, raw) in invalid_cases.iter().enumerate() {
        assert!(
            parse(raw).is_err(),
            "invalid JSON case #{i} unexpectedly succeeded: {raw}"
        );
    }

    // 2. Pathological 200-level deep JSON nesting must return Err without stack overflow
    let deep_obj = format!("{}{}", "{\"a\":".repeat(200), "1".to_string() + &"}".repeat(200));
    assert!(parse(&deep_obj).is_err(), "200-deep JSON object must error cleanly");
    let deep_arr = format!("{{\"nodes\":{}}}", "[".repeat(200) + &"]".repeat(200));
    assert!(parse(&deep_arr).is_err(), "200-deep JSON array must error cleanly");

    // 3. Wrong field types + huge numeric bounds + multi-byte escape in JSON string
    let weird_valid = r#"{
        "title": "Weird \\中🚀 JSON",
        "cols": 99999999,
        "groups": "not-an-array",
        "nodes": [{"id": "a", "label": "Alpha", "span": -3, "parent": "missing"}],
        "edges": [{"from": "a", "to": "b", "weight": 0}]
    }"#;
    assert_pipeline_survives_adversarial_input(weird_valid, "weird_valid_json");

    // 4. Cyclic JSON IR: BOTH cyclic group parent hierarchy AND cyclic edge graph!
    let cyclic_json = r#"{
        "kind": "arch",
        "direction": "LR",
        "title": "Cyclic Group & Edge JSON IR",
        "groups": [
            {"id": "g1", "label": "Cycle A", "parent": "g2", "tone": "primary"},
            {"id": "g2", "label": "Cycle B", "parent": "g1", "tone": "accent"},
            {"id": "g3", "label": "Self Parent", "parent": "g3", "tone": "warning"},
            {"id": "g4", "label": "Dangling Parent", "parent": "does_not_exist", "tone": "info"}
        ],
        "nodes": [
            {"id": "n1", "label": "Alpha 🚀", "parent": "g1"},
            {"id": "n2", "label": "Beta 服务", "parent": "g2"},
            {"id": "n3", "label": "Gamma", "parent": "g3"},
            {"id": "n4", "label": "Delta", "parent": "g4"},
            {"id": "n5", "label": "Orphan", "parent": "nonexistent_group"}
        ],
        "edges": [
            {"from": "n1", "to": "n2", "label": "1->2"},
            {"from": "n2", "to": "n3", "label": "2->3"},
            {"from": "n3", "to": "n4", "label": "3->4"},
            {"from": "n4", "to": "n1", "label": "4->1 back"},
            {"from": "n1", "to": "n1", "label": "self"},
            {"from": "n2", "to": "n5", "bidirectional": true}
        ]
    }"#;
    let diag = parse(cyclic_json).expect("cyclic JSON IR should sanitize and parse");
    let scene = layout(&diag, 0);
    let eval = evaluate_scene(&scene);
    assert_eq!(scene.nodes.len(), 5);
    assert_eq!(eval.node_overlaps, 0, "cyclic JSON IR produced node overlaps");
    let svg = render_svg(&scene, &Theme::linear_dark());
    assert_valid_svg(&svg, "cyclic_json");
    let png = render_png(&scene, &Theme::linear_dark(), 1.0);
    assert_valid_png(&png, "cyclic_json");
    let dsl = to_rulen_dsl(&diag);
    assert!(!dsl.is_empty());
}

#[test]
fn adversarial_deeply_nested_subgraphs_across_all_dialects() {
    const DEPTH: usize = 10;

    // 1. Native .rulen 10-level nested containers
    let mut native = String::from("diagram: arch\ndirection: TB\ntitle: \"10-Level Nested Native\"\n");
    for d in 0..DEPTH {
        let pad = "  ".repeat(d);
        native.push_str(&format!("{pad}group l{d} \"Tier L{d}\" [tone=primary] {{\n"));
    }
    let inner_pad = "  ".repeat(DEPTH);
    native.push_str(&format!("{inner_pad}leaf_a: \"Leaf Alpha\" [icon=server]\n"));
    native.push_str(&format!("{inner_pad}leaf_b: \"Leaf Beta\" [icon=db, shape=cylinder]\n"));
    for d in (0..DEPTH).rev() {
        let pad = "  ".repeat(d);
        native.push_str(&format!("{pad}}}\n"));
    }
    native.push_str("ext: \"Edge\" [icon=globe]\next -> leaf_a: \"ingress\"\nleaf_a -> leaf_b: \"tx\"\nleaf_b -> ext: \"reply\" [style=dashed]\n");

    // 2. Mermaid flowchart 10-level nested subgraphs
    let mut mmd = String::from("flowchart TB\n");
    for d in 0..DEPTH {
        let pad = "  ".repeat(d);
        mmd.push_str(&format!("{pad}subgraph sg{d} [Subgraph L{d}]\n"));
    }
    mmd.push_str(&format!("{inner_pad}A[Core A] --> B[(Core B)]\n"));
    for d in (0..DEPTH).rev() {
        let pad = "  ".repeat(d);
        mmd.push_str(&format!("{pad}end\n"));
    }
    mmd.push_str("Edge([Client]) --> A\n");

    // 3. Graphviz DOT 10-level nested clusters
    let mut dot = String::from("digraph Nested10 {\n");
    for d in 0..DEPTH {
        let pad = "  ".repeat(d);
        dot.push_str(&format!("{pad}subgraph cluster_d{d} {{\n{pad}  label=\"Cluster {d}\";\n"));
    }
    dot.push_str(&format!("{inner_pad}n1 -> n2 [label=\"rpc\"];\n"));
    for d in (0..DEPTH).rev() {
        let pad = "  ".repeat(d);
        dot.push_str(&format!("{pad}}}\n"));
    }
    dot.push_str("  root -> n1;\n}\n");

    // 4. Structured JSON IR 10-level nested groups
    let mut groups_json = Vec::new();
    for d in 0..DEPTH {
        let parent = if d == 0 {
            String::new()
        } else {
            format!(",\"parent\":\"j{}\"", d - 1)
        };
        groups_json.push(format!("{{\"id\":\"j{d}\",\"label\":\"JSON L{d}\"{parent}}}"));
    }
    let json = format!(
        "{{\"kind\":\"arch\",\"groups\":[{}],\"nodes\":[{{\"id\":\"a\",\"parent\":\"j{}\"}},{{\"id\":\"b\",\"parent\":\"j{}\"}}],\"edges\":[{{\"from\":\"a\",\"to\":\"b\"}}]}}",
        groups_json.join(","),
        DEPTH - 1,
        DEPTH - 1
    );

    for (name, src) in [
        ("nested10_native", native.as_str()),
        ("nested10_mermaid", mmd.as_str()),
        ("nested10_dot", dot.as_str()),
        ("nested10_json", json.as_str()),
    ] {
        let diag = parse(src).unwrap_or_else(|e| panic!("{name}: parse failed: {e}"));
        let scene = layout(&diag, 0);
        let eval = evaluate_scene(&scene);
        assert_eq!(scene.groups.len(), DEPTH, "{name}: expected {DEPTH} groups");
        assert_eq!(eval.node_overlaps, 0, "{name}: unexpected node overlaps");

        // Strict parent-encloses-child geometric invariant across all 10 depths
        for g in &scene.groups {
            if let Some(ref pid) = g.parent {
                let parent = scene.groups.iter().find(|p| &p.id == pid).expect("parent group");
                assert!(
                    parent.rect.x <= g.rect.x
                        && parent.rect.y <= g.rect.y
                        && parent.rect.right() >= g.rect.right()
                        && parent.rect.bottom() >= g.rect.bottom(),
                    "{name}: parent {} does not enclose child {}",
                    parent.id,
                    g.id
                );
            }
        }

        let svg = render_svg(&scene, &Theme::blueprint());
        assert_valid_svg(&svg, name);
        let png = render_png(&scene, &Theme::blueprint(), 1.0);
        assert_valid_png(&png, name);
    }
}

#[test]
fn adversarial_cjk_and_emoji_labels_across_all_font_fallback_modes() {
    let src = r#"
        diagram: arch
        direction: LR
        legend: auto
        title: "🚀 全球多语言引擎 · 日本語テスト · 한국어 게이트웨이 🌐"
        subtitle: "验证 CJK + Emoji + XML特殊字符 <&>\"' 在无字体/仅DejaVu环境下的优雅降级"

        group cn "☁️ 亚太集群 (東京 · 서울 · 上海)" [icon=cloud, badge="v4.1 ⚡", tone=primary] {
          gw: "🛡️ 零信任网关 <Edge & WAF>" [icon=shield, sub="HTTP/3 · 遅延 < 5ms 🔥", badge="PROD ✅", tone=info]
          ai: "🧠 推理エンジン (LLM)" [icon=llm, sub="FP8 · 吞吐 120k tok/s 🚀", tone=accent]
        }
        db: "📦 分布式存储 (데이터베이스)" [shape=cylinder, icon=db, sub="Multi-Region · 99.999%", tone=success]

        gw -> ai: "⚡ gRPC 流式推理 (中文 & 日本語)"
        ai -> db: "💾 异步落盘 (Async Write)" [style=dashed]
        db -> gw: "🔍 缓存命中 <OK>" [style=dotted]
    "#;

    let diag = parse(src).expect("parse multilingual cjk+emoji");
    let scene = layout(&diag, 0);
    let eval = evaluate_scene(&scene);
    assert_eq!(eval.node_overlaps, 0, "cjk+emoji graph had node overlaps");

    let theme = Theme::linear_dark();
    let svg = render_svg(&scene, &theme);
    assert_valid_svg(&svg, "cjk_emoji_svg");
    assert!(svg.contains("&lt;Edge &amp; WAF&gt;"), "XML escaping failed in SVG");
    assert!(svg.contains("🚀") && svg.contains("日本語テスト") && svg.contains("한국어"));

    let html = render_html(&scene, &theme);
    assert!(html.starts_with("<!DOCTYPE html>") && html.contains("<svg"));

    let asc = render_ascii(&scene);
    assert!(asc.is_ascii(), "ASCII render leaked non-ASCII char");

    // 1. Default system font stack
    let png_sys = render_png(&scene, &theme, 1.0);
    assert_valid_png(&png_sys, "cjk_emoji_system_png");

    // 2. Latin-only stack (simulates Linux ubuntu-latest with only DejaVu/Liberation installed)
    let latin_only = FontStack::without_cjk();
    let png_latin = render_png_with_fonts(&scene, &theme, 1.0, &latin_only);
    assert_valid_png(&png_latin, "cjk_emoji_latin_only_png");

    // 3. Zero-font stack (simulates bare scratch/Alpine containers with zero system TTFs)
    let empty_fonts = FontStack::empty();
    let png_empty = render_png_with_fonts(&scene, &theme, 1.0, &empty_fonts);
    assert_valid_png(&png_empty, "cjk_emoji_fontless_png");
}

#[test]
fn stress_200_node_dense_graph_layout_and_render() {
    // 200 nodes across 10 domain tiers (20 nodes/tier) with ~520 dense edges
    // including forward links, skip-tier links, cross-tier fan-out, back-edges, and self-loops.
    let mut src = String::from(
        "diagram: arch\ndirection: TB\ntitle: \"200-Node Dense Mesh Stress Test\"\n",
    );
    const TIERS: usize = 10;
    const PER_TIER: usize = 20;
    const TOTAL_NODES: usize = TIERS * PER_TIER;

    for t in 0..TIERS {
        let tone = match t % 5 {
            0 => "primary",
            1 => "accent",
            2 => "success",
            3 => "warning",
            _ => "info",
        };
        src.push_str(&format!(
            "group tier_{t} \"Cluster Tier {t}\" [icon=layers, tone={tone}] {{\n"
        ));
        for k in 0..PER_TIER {
            let id = t * PER_TIER + k;
            src.push_str(&format!(
                "  n{id}: \"Svc {id}\" [icon=server, sub=\"t{t}.k{k}\"]\n"
            ));
        }
        src.push_str("}\n");
    }

    let mut edge_count = 0usize;
    for t in 0..(TIERS - 1) {
        for k in 0..PER_TIER {
            let u = t * PER_TIER + k;
            // Direct forward link to next tier
            let v1 = (t + 1) * PER_TIER + k;
            if k % 4 == 0 {
                src.push_str(&format!("n{u} -> n{v1}: \"rpc-{u}\"\n"));
            } else {
                src.push_str(&format!("n{u} -> n{v1}\n"));
            }
            edge_count += 1;

            // Diagonal dense fan-out link
            let v2 = (t + 1) * PER_TIER + ((k + 3) % PER_TIER);
            src.push_str(&format!("n{u} --> n{v2}\n"));
            edge_count += 1;

            // Skip-tier long edge every 2nd node
            if t + 2 < TIERS && k % 2 == 0 {
                let v3 = (t + 2) * PER_TIER + ((k + 5) % PER_TIER);
                src.push_str(&format!("n{u} ..> n{v3}\n"));
                edge_count += 1;
            }
        }
    }
    // Add cyclic feedback edges and self-loops
    for i in (0..TOTAL_NODES).step_by(25) {
        let back_to = i.saturating_sub(PER_TIER);
        if back_to != i {
            src.push_str(&format!("n{i} --> n{back_to}: \"retry\"\n"));
            edge_count += 1;
        }
        src.push_str(&format!("n{i} -> n{i}\n"));
        edge_count += 1;
    }

    let diag = parse(&src).expect("parse 200-node dense graph");
    assert_eq!(diag.nodes.len(), TOTAL_NODES);
    assert!(edge_count >= 450, "expected dense graph >= 450 edges, got {edge_count}");

    let t0 = Instant::now();
    let scene = layout(&diag, 0);
    let layout_elapsed = t0.elapsed();

    assert_eq!(scene.nodes.len(), TOTAL_NODES);
    assert_eq!(scene.groups.len(), TIERS);
    assert!(
        scene.width.is_finite() && scene.height.is_finite() && scene.width > 0.0 && scene.height > 0.0,
        "200-node graph produced invalid dimensions {}x{}",
        scene.width,
        scene.height
    );
    assert!(
        layout_elapsed.as_secs_f64() < 15.0,
        "200-node dense layout took too long: {:.2}s",
        layout_elapsed.as_secs_f64()
    );

    let eval = evaluate_scene(&scene);
    assert_eq!(
        eval.node_overlaps, 0,
        "200-node dense graph had {} node overlaps",
        eval.node_overlaps
    );

    let theme = Theme::vercel_mono();
    let svg = render_svg(&scene, &theme);
    assert_valid_svg(&svg, "stress_200_svg");
    assert!(svg.contains("Svc 0") && svg.contains("Svc 199"));

    // Render valid PNG at 0.5x scale (fits cleanly within 8192px cap even for massive 200-node canvas)
    let png = render_png(&scene, &theme, 0.5);
    assert_valid_png(&png, "stress_200_png");

    let asc = render_ascii(&scene);
    assert!(asc.is_ascii());
}

#[test]
fn adversarial_mcp_jsonrpc_error_handling_and_depth_guards() {
    // Malformed JSON -> JSON-RPC -32700 parse error
    let parse_err = handle_jsonrpc_message("{not valid json").expect("error response");
    assert!(parse_err.contains("-32700"));

    // 200-deep JSON nesting -> clean -32700 parse error without stack overflow
    let deep = format!("{}{}", "{\"a\":".repeat(200), "1".to_string() + &"}".repeat(200));
    let deep_err = handle_jsonrpc_message(&deep).expect("depth error response");
    assert!(deep_err.contains("-32700"));

    // Notification (no id) -> None
    assert!(
        handle_jsonrpc_message(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none()
    );

    // Unknown method -> -32601
    let unknown = handle_jsonrpc_message(r#"{"jsonrpc":"2.0","id":9,"method":"bogus/method"}"#)
        .expect("unknown method");
    assert!(unknown.contains("-32601"));

    // Tool call with missing source -> isError: true
    let missing = handle_jsonrpc_message(
        r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"render_diagram","arguments":{}}}"#,
    )
    .expect("missing arg");
    assert!(missing.contains("\"isError\":true"));

    // Tool call with broken JSON IR -> isError: true
    let bad_ir = handle_jsonrpc_message(
        r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"render_diagram","arguments":{"source":"{\"nodes\":[}"}}}"#,
    )
    .expect("bad ir");
    assert!(bad_ir.contains("\"isError\":true"));

    // Tool call with CJK + emoji multimodal PNG -> isError: false + base64 PNG image block
    let cjk_png = handle_jsonrpc_message(
        r#"{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"render_diagram","arguments":{"source":"a: \"网关 🚀\"\nb: \"存储 💾\"\na -> b: \"TLS\"","format":"png","scale":1.0}}}"#,
    )
    .expect("cjk png");
    assert!(cjk_png.contains("\"isError\":false"));
    assert!(cjk_png.contains("\"type\":\"image\"") && cjk_png.contains("iVBORw0KGgo"));
}

#[test]
fn github_mermaid_classdef_style_linkstyle_and_init_end_to_end() {
    let src = r#"
        %%{init: {'theme': 'dark'}}%%
        flowchart LR
          classDef edge fill:#0F172A,stroke:#38BDF8,color:#E0F2FE,stroke-width:2px
          classDef pastel fill:#FEF3C7,stroke:#D97706,stroke-width:2px
          classDef crit fill:#450A0A,stroke:#F87171,color:white,stroke-dasharray:5 4
          A([Edge 网关 🚀]):::edge -->|TLS| B[Cache 缓存]:::pastel
          B -.->|Alert| C{Incident 告警}:::crit
          class A edge
          style B fill:#FEF3C7,stroke:#F59E0B
          linkStyle default stroke:#64748B,stroke-width:1.5px
          linkStyle 0 stroke:#38BDF8,stroke-width:2.5px
          linkStyle 1 stroke:#F87171,stroke-dasharray:6 4
    "#;
    let diag = parse(src).expect("parse github styled mermaid");
    assert_eq!(diag.theme.as_deref(), Some("linear-dark"));
    let scene = layout(&diag, 0);
    let eval = evaluate_scene(&scene);
    assert_eq!(eval.node_overlaps, 0);
    assert_eq!(eval.edge_node_crossings, 0);

    let theme = Theme::by_name(diag.theme.as_deref().unwrap_or("linear-dark"));
    let svg = render_svg(&scene, &theme);
    assert_valid_svg(&svg, "github_mmd_svg");
    // Verify custom node fill/stroke/text, auto-contrast dark text on light pastel fill, and linkStyle stroke
    assert!(svg.contains("#0F172A") && svg.contains("#38BDF8") && svg.contains("#E0F2FE"));
    assert!(svg.contains("#FEF3C7") && svg.contains("#0F172A")); // auto-contrast dark text on pastel yellow
    assert!(svg.contains("#F87171") && svg.contains("stroke-dasharray=\"5 4\""));

    let html = render_html(&scene, &theme);
    assert!(html.starts_with("<!DOCTYPE html>") && html.contains("#38BDF8"));

    let png_sys = render_png(&scene, &theme, 1.0);
    assert_valid_png(&png_sys, "github_mmd_png_sys");
    let png_latin = render_png_with_fonts(&scene, &theme, 1.0, &FontStack::without_cjk());
    assert_valid_png(&png_latin, "github_mmd_png_latin");
    let png_empty = render_png_with_fonts(&scene, &theme, 1.0, &FontStack::empty());
    assert_valid_png(&png_empty, "github_mmd_png_empty");
}

#[test]
fn mermaid_timeline_and_gantt_all_renderers_and_malformed_inputs() {
    let timeline_src = r#"
        %%{init: {'theme': 'linear-dark'}}%%
        timeline
          title 产品路线图 · Product Timeline 🚀
          section Phase 1
            2026 Q1 : Core Engine 核心引擎 : Zero Deps
                    : HD PNG Rasterizer
          section Phase 2
            2026 Q2 : GitHub Mermaid CSS : Timeline & Gantt
    "#;
    let gantt_src = r#"
        %%{init: {'theme': 'stripe-light'}}%%
        gantt
          title 研发排期 · Delivery Roadmap 🔥
          dateFormat YYYY-MM-DD
          section Core
          Architecture 设计 :done, t1, 2026-01-01, 14d
          Implementation    :active, crit, t2, after t1, 2w
          Release v4.2      :milestone, m1, after t2, 0d
    "#;

    for (name, src) in [("timeline_e2e", timeline_src), ("gantt_e2e", gantt_src)] {
        let diag = parse(src).unwrap_or_else(|e| panic!("{name}: parse err: {e}"));
        let scene = layout(&diag, 0);
        let eval = evaluate_scene(&scene);
        assert!(eval.score >= 95.0, "{name}: low eval score {}", eval.score);

        let theme = Theme::by_name(diag.theme.as_deref().unwrap_or("linear-dark"));
        let svg = render_svg(&scene, &theme);
        assert_valid_svg(&svg, name);
        let html = render_html(&scene, &theme);
        assert!(html.starts_with("<!DOCTYPE html>") && html.contains("<svg"));
        let uni = render_unicode(&scene);
        assert!(!uni.trim().is_empty());
        let asc = render_ascii(&scene);
        assert!(asc.is_ascii(), "{name}: non-ASCII leaked into ASCII output");

        // Verify PNG across system, Latin-only, and fontless stacks
        assert_valid_png(&render_png(&scene, &theme, 1.0), name);
        assert_valid_png(
            &render_png_with_fonts(&scene, &theme, 1.0, &FontStack::without_cjk()),
            name,
        );
        assert_valid_png(
            &render_png_with_fonts(&scene, &theme, 1.0, &FontStack::empty()),
            name,
        );
        assert!(!to_rulen_dsl(&diag).is_empty());
    }

    // Adversarial malformed timeline & gantt inputs must never panic
    let broken_cases = [
        ("empty_timeline", "timeline\n"),
        ("orphan_timeline_events", "timeline\n  : orphan1 : orphan2\n  section\n  2026\n"),
        ("empty_gantt", "gantt\n  title Empty\n"),
        (
            "broken_gantt_dates_and_refs",
            "gantt\n  dateFormat INVALID\n  section Broken\n  Task A : crit, active, done, after nonexistent, -5d\n  Task B : 9999-99-99, 999999d\n  Bare line without colon\n  : empty label\n",
        ),
        ("unclosed_init_directive", "%%{init: {'theme': 'dark'\nflowchart LR\n  A --> B\n"),
    ];
    for (name, src) in broken_cases {
        assert_pipeline_survives_adversarial_input(src, name);
    }
}

#[test]
fn mermaid_mindmap_all_renderers_fontless_png_and_malformed_inputs() {
    let mm_src = r#"
        %%{init: {'theme': 'linear-dark'}}%%
        mindmap
          title: 架构能力导图 · AI Mindmap
          root((核心引擎 Core))
            (推理引擎)
              ::icon(fa fa-bolt)
              [vLLM 集群]
              ))超低延迟((
            (安全治理)
              ::icon(fa fa-shield)
              )Cloud Zero-Trust(
              ((Audit))
            (可观测性)
              ::icon(fa fa-chart-line)
              {{OTel Mesh}}
              [Eval Score 100%]
            (开发者体验)
              ::icon(fa fa-code)
              [Live Studio 🚀]
    "#;

    let diag = parse(mm_src).expect("parse mindmap");
    let scene = layout(&diag, 0);
    let eval = evaluate_scene(&scene);
    assert!(
        eval.score >= 95.0,
        "mindmap score too low: {:.1} ({:?})",
        eval.score,
        eval.notes
    );
    assert_eq!(eval.node_overlaps, 0);
    assert_eq!(eval.edge_crossings, 0);
    assert_eq!(eval.edge_node_crossings, 0);

    let theme = Theme::linear_dark();
    let svg = render_svg(&scene, &theme);
    assert_valid_svg(&svg, "mindmap_svg");
    assert!(
        svg.contains(" C "),
        "mindmap SVG should render smooth cubic Bezier curves"
    );

    let html = render_html(&scene, &theme);
    assert!(html.starts_with("<!DOCTYPE html>") && html.contains("<svg"));

    let uni = render_unicode(&scene);
    assert!(uni.contains("◉") && (uni.contains("├─") || uni.contains("╰─")));
    let asc = render_ascii(&scene);
    assert!(asc.is_ascii(), "mindmap ASCII output leaked non-ASCII");

    // Cross-platform PNG rendering across system, Latin-only, and fontless stacks
    assert_valid_png(&render_png(&scene, &theme, 1.0), "mindmap_png");
    assert_valid_png(
        &render_png_with_fonts(&scene, &theme, 1.0, &FontStack::without_cjk()),
        "mindmap_latin_png",
    );
    assert_valid_png(
        &render_png_with_fonts(&scene, &theme, 1.0, &FontStack::empty()),
        "mindmap_fontless_png",
    );

    // Adversarial malformed mindmaps must never panic
    let broken = [
        ("empty_mindmap", "mindmap\n"),
        (
            "wild_indent_and_unclosed_shapes",
            "mindmap\n  root((A\n        ))BrokenBang\n  )UnclosedCloud\n\t\t\tDeepTab\nUnindentedSibling\n",
        ),
        (
            "deep_20_level_mindmap",
            &(0..20)
                .map(|d| format!("{}node_{d}", "  ".repeat(d + 1)))
                .fold("mindmap\n".to_string(), |mut acc, line| {
                    acc.push_str(&line);
                    acc.push('\n');
                    acc
                }),
        ),
    ];
    for (name, src) in broken {
        assert_pipeline_survives_adversarial_input(src, name);
    }
}

#[test]
fn mermaid_pie_and_quadrant_all_renderers_fontless_png_and_malformed_inputs() {
    let pie_src = r#"
        %%{init: {'theme': 'linear-dark'}}%%
        pie showData
          title 计算预算 · Compute Allocation
          "推理集群 Inference" : 420
          "训练 Training" : 260
          "存储 Storage" : 140
          "安全 Guardrails" : 80
    "#;
    let quad_src = r#"
        %%{init: {'theme': 'stripe-light'}}%%
        quadrantChart
          title 技术选型矩阵 · Engine Quadrant
          x-axis Heavy --> Sub-1MB
          y-axis Basic --> Studio
          quadrant-1 Leaders
          quadrant-2 Studio Heavy
          quadrant-3 Legacy
          quadrant-4 Fast Minimal
          rulen v4.4: [0.94, 0.95] radius: 9, color: #10B981
          D2: [0.64, 0.78]
          Mermaid: [0.22, 0.60]
          Graphviz: [0.75, 0.25]
    "#;

    for (name, src) in [("pie_e2e", pie_src), ("quadrant_e2e", quad_src)] {
        let diag = parse(src).unwrap_or_else(|e| panic!("{name}: parse err: {e}"));
        let scene = layout(&diag, 0);
        let eval = evaluate_scene(&scene);
        assert!(eval.score >= 95.0, "{name}: low score {}", eval.score);

        let theme = Theme::by_name(diag.theme.as_deref().unwrap_or("linear-dark"));
        let svg = render_svg(&scene, &theme);
        assert_valid_svg(&svg, name);
        let html = render_html(&scene, &theme);
        assert!(html.starts_with("<!DOCTYPE html>") && html.contains("<svg"));
        let uni = render_unicode(&scene);
        assert!(!uni.trim().is_empty());
        let asc = render_ascii(&scene);
        assert!(asc.is_ascii(), "{name}: non-ASCII leaked into ASCII output");

        // Cross-platform PNG rendering across system, Latin-only, and fontless stacks
        assert_valid_png(&render_png(&scene, &theme, 1.0), name);
        assert_valid_png(
            &render_png_with_fonts(&scene, &theme, 1.0, &FontStack::without_cjk()),
            name,
        );
        assert_valid_png(
            &render_png_with_fonts(&scene, &theme, 1.0, &FontStack::empty()),
            name,
        );
        assert!(!to_rulen_dsl(&diag).is_empty());
    }

    // Adversarial malformed pie & quadrantChart inputs must never panic
    let broken = [
        ("empty_pie", "pie\n"),
        ("single_100_pie", "pie showData\n  \"All\" : 100\n"),
        ("bad_pie_values", "pie\n  \"Neg\" : -5\n  \"NaN\" : NaN\n  \"Zero\" : 0\n  NoColonLine\n"),
        ("empty_quadrant", "quadrantChart\n  title Empty\n"),
        (
            "broken_quadrant_coords",
            "quadrantChart\n  Bad1: [NaN, 0.5]\n  Bad2: [999, -999]\n  Bad3: [missing]\n  NoBrackets: 0.5, 0.5\n",
        ),
    ];
    for (name, src) in broken {
        assert_pipeline_survives_adversarial_input(src, name);
    }
}

#[test]
fn from_sql_and_from_compose_fontless_png_and_malformed_resilience() {
    let sql = r#"
        CREATE TABLE `users` (
          `id` BIGINT PRIMARY KEY AUTO_INCREMENT,
          `email` VARCHAR(255) UNIQUE NOT NULL
        );
        CREATE TABLE orders (
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          user_id BIGINT NOT NULL REFERENCES users(id),
          total_cents INT NOT NULL
        );
    "#;
    let compose = r#"
services:
  traefik:
    image: traefik:v3.1
    ports: ["443:443"]
    networks: [edge]
    depends_on: [backend]
  backend:
    image: node:22-alpine
    networks: [app]
    depends_on:
      mongo:
        condition: service_healthy
      rabbitmq:
        condition: service_started
  mongo:
    image: mongo:7
    networks: [data]
  rabbitmq:
    image: rabbitmq:3-management
    networks: [data]
"#;

    let d_sql = rulen_parse::parse_sql(sql).expect("parse sql");
    let d_cmp = rulen_parse::parse_compose(compose).expect("parse compose");
    assert_eq!(d_cmp.find_node("traefik").unwrap().icon.as_deref(), Some("router"));
    assert_eq!(d_cmp.find_node("mongo").unwrap().icon.as_deref(), Some("db"));
    assert_eq!(d_cmp.find_node("rabbitmq").unwrap().icon.as_deref(), Some("queue"));

    for (name, diag) in [("from_sql", d_sql), ("from_compose", d_cmp)] {
        let scene = layout(&diag, 0);
        let eval = evaluate_scene(&scene);
        assert_eq!(eval.node_overlaps, 0, "{name}: overlaps");
        assert!(eval.score >= 95.0, "{name}: low score {}", eval.score);

        let theme = Theme::by_name(diag.theme.as_deref().unwrap_or("linear-dark"));
        assert_valid_svg(&render_svg(&scene, &theme), name);
        assert_valid_png(&render_png(&scene, &theme, 1.0), name);
        assert_valid_png(
            &render_png_with_fonts(&scene, &theme, 1.0, &FontStack::without_cjk()),
            name,
        );
        assert_valid_png(
            &render_png_with_fonts(&scene, &theme, 1.0, &FontStack::empty()),
            name,
        );
        assert!(render_ascii(&scene).is_ascii());
    }

    // Adversarial malformed SQL & Compose YAML must never panic
    for bad_sql in [
        "",
        "CREATE TABLE broken (id INT, 'unterminated",
        "CREATE TABLE x ((( ))) ; /* unclosed",
        "ALTER TABLE missing ADD FOREIGN KEY (a) REFERENCES ghost(b);",
    ] {
        let d = rulen_parse::parse_sql(bad_sql).expect("resilient sql");
        let s = layout(&d, 0);
        assert_valid_svg(&render_svg(&s, &Theme::by_name("notion")), "bad_sql");
    }
    for bad_yml in [
        "",
        "services:\n  broken:\n    depends_on:\n      - self\n      - missing\n    ports: [\"unclosed\n",
        "\t\t::: invalid yaml :::\nservices:\n  \"unclosed:\n",
    ] {
        let d = rulen_parse::parse_compose(bad_yml).expect("resilient compose");
        let s = layout(&d, 0);
        assert_valid_svg(&render_svg(&s, &Theme::linear_dark()), "bad_compose");
    }
}
