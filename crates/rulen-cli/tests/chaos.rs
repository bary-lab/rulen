//! Extreme graph topology chaos tests & end-to-end pipeline verification for `rulen`.

use rulen_layout::{evaluate_scene, layout, layout_autofix};
use rulen_parse::{parse, to_rulen_dsl};
use rulen_render::{render_ascii, render_png, render_svg, render_unicode};
use rulen_theme::Theme;

fn assert_renders_all_formats(src: &str, name: &str) {
    let diag = parse(src).unwrap_or_else(|e| panic!("{name}: parse failed: {e}"));
    let (scene, eval, _) = layout_autofix(&diag, 6);
    assert!(
        scene.width > 0.0 && scene.height > 0.0 && scene.width.is_finite() && scene.height.is_finite(),
        "{name}: invalid canvas dimensions {}x{}",
        scene.width,
        scene.height
    );
    assert_eq!(
        eval.node_overlaps, 0,
        "{name}: unexpected node overlaps ({:?})",
        eval
    );

    let theme = Theme::linear_dark();
    let svg = render_svg(&scene, &theme);
    assert!(svg.starts_with("<svg") && svg.trim_end().ends_with("</svg>"));

    let png = render_png(&scene, &theme, 1.0);
    assert!(
        png.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]),
        "{name}: invalid PNG header"
    );
    assert!(png.ends_with(b"IEND\xAE\x42\x60\x82"), "{name}: invalid PNG trailer");

    let uni = render_unicode(&scene);
    assert!(!uni.trim().is_empty(), "{name}: empty unicode render");
    let asc = render_ascii(&scene);
    assert!(asc.is_ascii(), "{name}: non-ascii char in ASCII render");
}

#[test]
fn chaos_triple_self_loops_and_parallel_multi_edges() {
    let src = r#"
        diagram: flow
        direction: TB
        title: "Chaos: Self-Loops & Multi-Edges"
        a: "State Coordinator" [icon=server, tone=primary]
        b: "Replica Worker" [icon=container, tone=accent]
        c: "Audit Sink" [icon=storage, tone=success]

        a -> a: "heartbeat (100ms)"
        a -> a: "lease renew" [style=dashed]
        a -> a: "gc compact" [style=dotted]
        a -> b: "append entries"
        a -> b: "install snapshot" [style=dashed]
        a -> b: "priority sync" [style=thick]
        b -> a: "vote reply"
        b -> a: "ack batch" [style=dashed]
        b -> c: "wal flush"
        c -> a: "checkpoint ok"
    "#;
    assert_renders_all_formats(src, "triple_self_loops_multi_edges");
}

#[test]
fn chaos_dense_cyclic_k5_tournament() {
    let src = r#"
        diagram: flow
        direction: LR
        title: "Chaos: Dense Cyclic K5"
        n1: "Node Alpha" [icon=server, tone=primary]
        n2: "Node Beta" [icon=server, tone=accent]
        n3: "Node Gamma" [icon=server, tone=success]
        n4: "Node Delta" [icon=server, tone=warning]
        n5: "Node Epsilon" [icon=server, tone=danger]

        n1 -> n2: "1->2"
        n2 -> n3: "2->3"
        n3 -> n4: "3->4"
        n4 -> n5: "4->5"
        n5 -> n1: "5->1"
        n1 -> n3: "1->3"
        n3 -> n5: "3->5"
        n5 -> n2: "5->2"
        n2 -> n4: "2->4"
        n4 -> n1: "4->1"
    "#;
    assert_renders_all_formats(src, "dense_k5");
}

#[test]
fn chaos_six_level_deep_nested_containers() {
    let src = r#"
        diagram: arch
        direction: TB
        title: "Chaos: 6-Level Deep Container Hierarchy"

        edge: "Global Edge CDN" [icon=globe, tone=info]
        group l1 "Level 1: Cloud Organization" [icon=cloud, tone=primary] {
          group l2 "Level 2: Region us-east-1" [tone=info] {
            group l3 "Level 3: Production VPC (10.0.0.0/16)" [dashed=true] {
              group l4 "Level 4: Availability Zone A" [tone=accent] {
                group l5 "Level 5: EKS Cluster" [icon=k8s, tone=success] {
                  group l6 "Level 6: Namespace payments-core" [tone=warning] {
                    svc1: "Ledger Engine" [icon=server, sub="Rust · 6 replicas"]
                    svc2: "Fraud Scorer" [icon=llm, sub="ONNX · GPU"]
                  }
                }
              }
            }
          }
        }
        db: "Multi-Region CockroachDB" [shape=cylinder, icon=db, tone=success]

        edge -> svc1: "mTLS gRPC"
        svc1 -> svc2: "risk check"
        svc2 -> svc1: "score=0.02" [style=dashed]
        svc1 -> db: "serializable tx"
    "#;
    let diag = parse(src).expect("parse 6-level nesting");
    let scene = layout(&diag, 0);
    assert_eq!(scene.groups.len(), 6);
    // Verify strict parent-encloses-child invariant across all 6 nesting depths
    for g in &scene.groups {
        if let Some(ref pid) = g.parent {
            let parent = scene.groups.iter().find(|p| &p.id == pid).unwrap();
            assert!(
                parent.rect.x <= g.rect.x
                    && parent.rect.y <= g.rect.y
                    && parent.rect.right() >= g.rect.right()
                    && parent.rect.bottom() >= g.rect.bottom(),
                "parent {} does not enclose child {}",
                parent.id,
                g.id
            );
        }
    }
    assert_renders_all_formats(src, "six_level_nesting");
}

#[test]
fn chaos_ultra_long_bilingual_cjk_english_labels() {
    let src = r#"
        diagram: arch
        direction: TB
        title: "超长中英混合架构图测试 — Ultra-Long Bilingual CJK + English Typography Stress"
        subtitle: "验证中文换行、英文长标识符截断保护、边标签零遮挡避让与容器标题边距"

        a: "分布式多区域智能路由与零信任安全认证网关服务 (Distributed Zero-Trust Edge Gateway v4.2)" [icon=shield, sub="支持 HTTP/3 QUIC · TLS 1.3 · 动态限流熔断与灰度流量染色", badge="EDGE-PRO", tone=primary]
        b: "超大规模异步消息削峰与事件溯源总线集群 (High-Throughput Event Sourcing Cluster)" [shape=queue, icon=queue, sub="Kafka KRaft · 128 分区 · 端到端 Exactly-Once 语义保障", tone=accent]
        c: "实时向量检索与混合稀疏稠密索引引擎 (Hybrid Dense+BM25 Vector Search Engine)" [shape=cylinder, icon=search, sub="HNSW + Product Quantization · P99 < 8ms @ 500M vectors", tone=success]

        a -> b: "高并发异步写入事件流 (Protobuf + Zstd 压缩批次 4MB)"
        b -> c: "增量 CDC 向量化嵌入同步管线 (Incremental Embedding Pipeline)"
        c -> a: "毫秒级语义召回与重排结果返回 (Top-K Reranked Results)" [style=dashed]
    "#;
    let diag = parse(src).expect("parse long bilingual");
    let scene = layout(&diag, 0);
    let eval = evaluate_scene(&scene);
    assert_eq!(eval.node_overlaps, 0);
    assert_eq!(eval.label_overlaps, 0);
    assert_renders_all_formats(src, "ultra_long_bilingual");
}

#[test]
fn chaos_empty_single_and_disconnected_graphs() {
    assert_renders_all_formats("diagram: flow\ntitle: \"Empty Graph\"\n", "empty");
    assert_renders_all_formats("diagram: flow\nsolo: \"Lonely Service\" [icon=server]", "single");
    assert_renders_all_formats(
        r#"
            diagram: flow
            a: "Island A1"
            b: "Island A2"
            c: "Island B1"
            d: "Island B2"
            e: "Isolated E"
            a -> b
            c -> d
        "#,
        "disconnected",
    );
}

#[test]
fn mermaid_round_trip_conversion_and_all_five_themes() {
    let mmd = r#"
        flowchart LR
          Client([Web Client]) -->|TLS| GW[API Gateway]
          subgraph Core [Core Mesh]
            GW --> Auth(Auth Service)
            GW --> Order(Order Service)
            Order --> DB[(PostgreSQL)]
            Order -.-> MQ[/Kafka Bus/]
          end
    "#;
    let d1 = parse(mmd).expect("parse mermaid");
    let dsl = to_rulen_dsl(&d1);
    let d2 = parse(&dsl).expect("re-parse converted rulen dsl");
    assert_eq!(d1.nodes.len(), d2.nodes.len());
    assert_eq!(d1.edges.len(), d2.edges.len());
    assert_eq!(d1.groups.len(), d2.groups.len());

    let scene = layout(&d2, 0);
    for tname in Theme::all_names() {
        let th = Theme::by_name(tname);
        let svg = render_svg(&scene, &th);
        let png = render_png(&scene, &th, 1.0);
        assert!(svg.contains("<svg"));
        assert!(png.starts_with(&[137, 80, 78, 71]));
    }
}
