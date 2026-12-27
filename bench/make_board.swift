import AppKit
import Foundation

struct Panel {
    let title: String
    let subtitle: String
    let badge: String
    let isWinner: Bool
    let imagePath: String
}

func makeBoard(
    outPath: String,
    headerTitle: String,
    headerSub: String,
    cols: Int,
    cellW: CGFloat,
    cellH: CGFloat,
    panels: [Panel]
) {
    let rows = Int(ceil(Double(panels.count) / Double(cols)))
    let pad: CGFloat = 36
    let gap: CGFloat = 28
    let headerH: CGFloat = 104
    let cardHeaderH: CGFloat = 66

    let totalW = pad * 2 + CGFloat(cols) * cellW + CGFloat(cols - 1) * gap
    let totalH = pad * 2 + headerH + CGFloat(rows) * (cellH + cardHeaderH) + CGFloat(rows - 1) * gap

    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: Int(totalW),
        pixelsHigh: Int(totalH),
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    )!

    NSGraphicsContext.saveGraphicsState()
    let baseCtx = NSGraphicsContext(bitmapImageRep: rep)!
    let cg = baseCtx.cgContext
    cg.translateBy(x: 0, y: totalH)
    cg.scaleBy(x: 1, y: -1)
    let ctx = NSGraphicsContext(cgContext: cg, flipped: true)
    NSGraphicsContext.current = ctx

    // Deep obsidian studio canvas
    NSColor(calibratedRed: 0.043, green: 0.055, blue: 0.078, alpha: 1).setFill()
    NSBezierPath(rect: CGRect(x: 0, y: 0, width: totalW, height: totalH)).fill()

    // Title accent bar
    NSColor(calibratedRed: 0.506, green: 0.549, blue: 0.973, alpha: 1).setFill()
    NSBezierPath(roundedRect: CGRect(x: pad, y: 28, width: 6, height: 54), xRadius: 3, yRadius: 3).fill()

    let titleAttrs: [NSAttributedString.Key: Any] = [
        .font: NSFont.systemFont(ofSize: 30, weight: .bold),
        .foregroundColor: NSColor(calibratedRed: 0.945, green: 0.961, blue: 0.976, alpha: 1),
    ]
    let subAttrs: [NSAttributedString.Key: Any] = [
        .font: NSFont.systemFont(ofSize: 16, weight: .regular),
        .foregroundColor: NSColor(calibratedRed: 0.580, green: 0.639, blue: 0.722, alpha: 1),
    ]
    (headerTitle as NSString).draw(at: CGPoint(x: pad + 20, y: 26), withAttributes: titleAttrs)
    (headerSub as NSString).draw(at: CGPoint(x: pad + 20, y: 64), withAttributes: subAttrs)

    for (idx, p) in panels.enumerated() {
        let r = idx / cols
        let c = idx % cols
        let x = pad + CGFloat(c) * (cellW + gap)
        let y = pad + headerH + CGFloat(r) * (cellH + cardHeaderH + gap)
        let cardRect = CGRect(x: x, y: y, width: cellW, height: cellH + cardHeaderH)

        // Panel card surface
        NSColor(calibratedRed: 0.078, green: 0.098, blue: 0.141, alpha: 1).setFill()
        let borderCol = p.isWinner
            ? NSColor(calibratedRed: 0.388, green: 0.400, blue: 0.945, alpha: 0.95)
            : NSColor(calibratedRed: 0.165, green: 0.196, blue: 0.271, alpha: 1)
        let path = NSBezierPath(roundedRect: cardRect, xRadius: 16, yRadius: 16)
        path.fill()
        borderCol.setStroke()
        path.lineWidth = p.isWinner ? 2.5 : 1.5
        path.stroke()

        // Panel header text
        let pTitleAttrs: [NSAttributedString.Key: Any] = [
            .font: NSFont.systemFont(ofSize: 20, weight: .bold),
            .foregroundColor: NSColor(calibratedRed: 0.945, green: 0.961, blue: 0.976, alpha: 1),
        ]
        let pSubAttrs: [NSAttributedString.Key: Any] = [
            .font: NSFont.monospacedSystemFont(ofSize: 13, weight: .medium),
            .foregroundColor: p.isWinner
                ? NSColor(calibratedRed: 0.204, green: 0.827, blue: 0.600, alpha: 1)
                : NSColor(calibratedRed: 0.580, green: 0.639, blue: 0.722, alpha: 1),
        ]
        (p.title as NSString).draw(at: CGPoint(x: x + 20, y: y + 12), withAttributes: pTitleAttrs)
        (p.subtitle as NSString).draw(at: CGPoint(x: x + 20, y: y + 39), withAttributes: pSubAttrs)

        // Badge pill on top right
        let badgeAttrs: [NSAttributedString.Key: Any] = [
            .font: NSFont.monospacedSystemFont(ofSize: 12, weight: .bold),
            .foregroundColor: p.isWinner
                ? NSColor(calibratedRed: 0.043, green: 0.055, blue: 0.078, alpha: 1)
                : NSColor(calibratedRed: 0.796, green: 0.835, blue: 0.882, alpha: 1),
        ]
        let bSize = (p.badge as NSString).size(withAttributes: badgeAttrs)
        let bRect = CGRect(x: x + cellW - bSize.width - 42, y: y + 18, width: bSize.width + 24, height: 26)
        (p.isWinner
            ? NSColor(calibratedRed: 0.204, green: 0.827, blue: 0.600, alpha: 1)
            : NSColor(calibratedRed: 0.145, green: 0.180, blue: 0.255, alpha: 1)).setFill()
        NSBezierPath(roundedRect: bRect, xRadius: 13, yRadius: 13).fill()
        (p.badge as NSString).draw(at: CGPoint(x: bRect.minX + 12, y: bRect.minY + 5), withAttributes: badgeAttrs)

        // Image viewport
        let imgBox = CGRect(x: x + 14, y: y + cardHeaderH, width: cellW - 28, height: cellH - 14)
        NSColor(calibratedRed: 0.055, green: 0.068, blue: 0.100, alpha: 1).setFill()
        let clipPath = NSBezierPath(roundedRect: imgBox, xRadius: 10, yRadius: 10)
        clipPath.fill()

        if let img = NSImage(contentsOfFile: p.imagePath) {
            NSGraphicsContext.saveGraphicsState()
            clipPath.addClip()
            // White backdrop behind transparent/light competitor diagrams if needed
            if !p.isWinner {
                NSColor.white.setFill()
                NSBezierPath(rect: imgBox).fill()
            }
            let iw = img.size.width
            let ih = img.size.height
            let scale = min((imgBox.width - 16) / max(iw, 1), (imgBox.height - 16) / max(ih, 1))
            let dw = iw * scale
            let dh = ih * scale
            let dest = CGRect(
                x: imgBox.midX - dw * 0.5,
                y: imgBox.midY - dh * 0.5,
                width: dw,
                height: dh
            )
            img.draw(in: dest, from: .zero, operation: .sourceOver, fraction: 1.0, respectFlipped: true, hints: [.interpolation: NSImageInterpolation.high.rawValue])
            NSGraphicsContext.restoreGraphicsState()
        }
    }

    NSGraphicsContext.restoreGraphicsState()
    let data = rep.representation(using: .png, properties: [:])!
    try! data.write(to: URL(fileURLWithPath: outPath))
    print("Wrote \(outPath) (\(data.count / 1024) KB)")
}

let root = URL(fileURLWithPath: #filePath)
    .deletingLastPathComponent()
    .deletingLastPathComponent()
    .path

makeBoard(
    outPath: "\(root)/renders/comparison_board.png",
    headerTitle: "rulen v4.0 vs Graphviz dot vs Mermaid-CLI — Head-to-Head Comparison",
    headerSub: "Identical 12-Service Cloud-Native Microservices Topology · Measured Locally on Apple Silicon macOS",
    cols: 2,
    cellW: 960,
    cellH: 780,
    panels: [
        Panel(
            title: "Graphviz (dot 16.1.2)",
            subtitle: "~157 MB C libs · 58.5ms SVG / 81.5ms PNG · 6,142ms / 100 SVGs",
            badge: "LEGACY C",
            isWinner: false,
            imagePath: "\(root)/renders/bench/graphviz_dot.png"
        ),
        Panel(
            title: "Mermaid-CLI (mmdc 12.2.0 + Chromium)",
            subtitle: "941.5 MB stack · 572.4ms SVG / 591.2ms PNG · 55,697ms / 100 SVGs",
            badge: "CHROMIUM",
            isWinner: false,
            imagePath: "\(root)/renders/bench/mermaid_cli.png"
        ),
        Panel(
            title: "rulen v4.0 — Linear Dark (Pure Rust)",
            subtitle: "735 KB · 0 deps · 3.8ms SVG · 51.0ms / 100 SVGs · Score 93.9 (1 cross)",
            badge: "1,091x FASTER",
            isWinner: true,
            imagePath: "\(root)/renders/bench/rulen_dark.png"
        ),
        Panel(
            title: "rulen v4.0 — Stripe Light (Pure Rust HD PNG)",
            subtitle: "37.2ms cold PNG (2.19x faster than Cairo!) · Vision MCP + DOT/JSON",
            badge: "1,312x SMALLER",
            isWinner: true,
            imagePath: "\(root)/renders/bench/rulen_light.png"
        ),
    ]
)

makeBoard(
    outPath: "\(root)/renders/flagship_gallery.png",
    headerTitle: "rulen v4.3 — 16 Flagship Diagrams · Live Studio, Markdown Extract & 6 Mermaid Dialects · Avg 97.6/100",
    headerSub: "100% Pure Rust (<900 KB Binary, 0 Deps, Browser Live Studio, Vision MCP PNG, 6 Themes, 36 Icons, Sketch & WASM)",
    cols: 4,
    cellW: 620,
    cellH: 410,
    panels: [
        Panel(title: "1. Cloud Microservices (Linear Dark)", subtitle: "3-level VPC/EKS/Data · Score 98.0 · 0 crossings!", badge: "0-CROSS ARCH", isWinner: true, imagePath: "\(root)/renders/latest/01_cloud_microservices.png"),
        Panel(title: "2. Multi-Agent MCP (Stripe Light)", subtitle: "Autonumber 1-17 · dividers · dog-ear note · Score 98.8", badge: "SEQUENCE", isWinner: true, imagePath: "\(root)/renders/latest/02_multi_agent_mcp_sequence.png"),
        Panel(title: "3. GPU Ray Tracing (Blueprint)", subtitle: "Vulkan RT + ReSTIR feedback · Score 93.2 · 0 crossings", badge: "PIPELINE", isWinner: true, imagePath: "\(root)/renders/latest/03_gpu_raytracing_pipeline.png"),
        Panel(title: "4. E-Commerce Schema (Notion Editorial)", subtitle: "8 tables · ER obstacle clearance · Score 99.3 · 0 cross", badge: "ER SCHEMA", isWinner: true, imagePath: "\(root)/renders/latest/04_ecommerce_er.png"),
        Panel(title: "5. Raft Consensus FSM (Nord)", subtitle: "Concentric rainbow arches · Score 93.8 · 0 crossings!", badge: "0-CROSS FSM", isWinner: true, imagePath: "\(root)/renders/latest/05_raft_consensus_fsm.png"),
        Panel(title: "6. AI Platform Grid (Linear Dark)", subtitle: "Exact tier permutation solver · Score 94.0 · 1 crossing", badge: "GRID", isWinner: true, imagePath: "\(root)/renders/latest/06_layered_system_architecture.png"),
        Panel(title: "7. Disaggregated LLM Cluster (Vercel)", subtitle: "Prefill/Decode RDMA · 36 icons · Score 93.4 · 0 cross", badge: "VERCEL MONO", isWinner: true, imagePath: "\(root)/renders/latest/08_llm_inference_cluster.png"),
        Panel(title: "8. Whiteboard Sketch Mode (Notion)", subtitle: "Excalidraw-meets-Linear double-stroke ink · Score 100.0", badge: "--SKETCH", isWinner: true, imagePath: "\(root)/renders/latest/09_whiteboard_sketch_demo.png"),
        Panel(title: "9. GitHub Mermaid classDef + linkStyle", subtitle: "%%{init}%% · classDef · :::cls · style · linkStyle · 100.0", badge: "MERMAID CSS", isWinner: true, imagePath: "\(root)/renders/latest/12_mermaid_github_styled.png"),
        Panel(title: "10. Mermaid classDiagram (Linear Dark)", subtitle: "UML stereotypes, fields/methods · Score 100.0 · 0 cross", badge: "UML CLASS", isWinner: true, imagePath: "\(root)/renders/latest/10_uml_class_architecture.png"),
        Panel(title: "11. Mermaid Gantt Roadmap (Linear Dark)", subtitle: "Sections, crit/done/active bars, milestones · 100.0", badge: "GANTT", isWinner: true, imagePath: "\(root)/renders/latest/13_product_roadmap_gantt.png"),
        Panel(title: "12. Mermaid Timeline (Linear Dark)", subtitle: "Chronological spine, section bands & cards · Score 100.0", badge: "TIMELINE", isWinner: true, imagePath: "\(root)/renders/latest/14_architecture_timeline.png"),
        Panel(title: "13. Mermaid Mindmap (Linear Dark)", subtitle: "Balanced radial tree · 6 limb colors · Bezier · 100.0", badge: "MINDMAP", isWinner: true, imagePath: "\(root)/renders/latest/15_ai_platform_mindmap.png"),
        Panel(title: "14. Drop-In Mermaid Flowchart (Vercel)", subtitle: "Zero-migration .mmd flowchart · Score 98.4 · 0 cross", badge: "MERMAID", isWinner: true, imagePath: "\(root)/renders/themes/mermaid_vercel-mono.png"),
        Panel(title: "15. AI Structured JSON IR + Legend", subtitle: "Zero-syntax-error LLM JSON + glass legend · Score 97.4", badge: "JSON + AI", isWinner: true, imagePath: "\(root)/renders/latest/11_json_graph_agent.png"),
        Panel(title: "16. Drop-In Graphviz .dot Upgrade", subtitle: "Zero-rewrite bench/microservices.dot · Score 94.9", badge: "GRAPHVIZ DOT", isWinner: true, imagePath: "\(root)/renders/latest/dot_dropin_upgrade.png"),
    ]
)
