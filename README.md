# `rulen`

**A sub-1MB (`653 KB`), zero-dependency, pure-Rust modern architecture & flowchart engine.**

[中文文档](README_ZH.md) · [Benchmark Report](BENCHMARK_REPORT.md) · [Competitor Analysis](COMPETITOR_ANALYSIS.md) · [Iteration Log](ITERATION_LOG.md)

---

`rulen` compiles concise text diagrams (native `.rulen` DSL or drop-in Mermaid) into **studio-grade vector SVGs**, **pure-Rust anti-aliased HD PNGs** (zero headless browser, zero Cairo/Pango, zero JVM), and **bitmask-resolved Unicode/ASCII terminal art** — in **under 0.5 ms per SVG** from a single **653 KB** binary with **zero external dependencies**.

![rulen vs Graphviz dot vs Mermaid-CLI](renders/comparison_board.png)

## Why `rulen`?

| Metric *(Measured Locally on Apple Silicon)* | **`rulen` (`release-lite`)** | **Graphviz `dot 16.1.2`** | **Mermaid-CLI `12.2.0`** |
| :--- | :---: | :---: | :---: |
| **Total Install Footprint** | **`653 KB`** *(1 binary, 0 deps)* | `~157 MB` *(14+ C libs)* | `941.5 MB` *(Node + Chromium)* |
| **Cold CLI Spawn (1 SVG)** | **`6.82 ms`** | `72.35 ms` | `592.05 ms` |
| **Cold CLI Spawn (1 PNG)** | **`71.71 ms`** *(pure Rust AA)* | `81.88 ms` *(Cairo C)* | `616.81 ms` *(Headless Chrome)* |
| **Batch 100 SVGs (in-proc)** | **`49.12 ms`** (`0.49 ms/fig`) | `5,792.35 ms` | `66,107.76 ms`* |
| **Default Aesthetics** | **5 studio themes + 25 icons + shadows** | 1995 monochrome boxes | Flat boxes + clipped headers |
| **AI / MCP Native** | **Built-in `<1,000` token stdio MCP + `eval --autofix`** | None | None |

---

## Six Real-World Complex Diagrams

![Six Real-World Complex Engineering Diagrams](renders/flagship_gallery.png)

1. **Cloud-Native Microservices** (`examples/01_cloud_microservices.rulen`) — 3-level nested VPC / EKS / Data clusters, `linear-dark`.
2. **Multi-Agent MCP Sequence** (`examples/02_multi_agent_mcp_sequence.rulen`) — 6 lifelines, stacked activation bars, nested `loop`/`par`/`alt` fragments, `stripe-light`.
3. **GPU Real-Time Ray Tracing Pipeline** (`examples/03_gpu_raytracing_pipeline.rulen`) — Vulkan KHR RT DAG + ReSTIR temporal feedback loop, `blueprint` (0 crossings).
4. **E-Commerce Core ER Schema** (`examples/04_ecommerce_er.rulen`) — 8 tables, `PK`/`FK`/`UK` badges, crow's-foot cardinality, `notion` (**100.0/100** score).
5. **Raft Consensus State Machine** (`examples/05_raft_consensus_fsm.rulen`) — Planar concentric rainbow back-edges, self-loops, `nord` (1 crossing).
6. **Layered AI Platform Architecture** (`examples/06_layered_system_architecture.rulen`) — 5 editorial grid tiers with obstacle-free corridor bus routing, `linear-dark`.

---

## Key Capabilities

- **Full Sugiyama + Compound Layout Suite**:
  - Eades-Lin-Smyth Feedback Arc Set cycle removal with `[*]` entry-root pinning
  - Optimal rank assignment & span tightening + label-aware inter-rank gap expansion
  - Cluster-aware multi-sweep barycenter + adjacent-transpose crossing minimization
  - 4-pass Brandes-Köpf balanced coordinate alignment
  - Arbitrary-depth nested containers (`group` / `subgraph` / `vpc` / `tier`) with bottom-up bounds & foreground frosted header pills
  - Dedicated layout engines for **Sequence**, **State**, **ER**, and **Architecture Grid** diagrams
- **Obstacle-Avoiding Rounded Orthogonal Routing**:
  - Sorted non-crossing perimeter ports with exact attachment on diamonds, circles, hexagons, cylinders, and slanted queues
  - Planar concentric rainbow nesting for cyclic back-edges & clean corridor-bus routing for skip-tier edges
  - Zero-occlusion floating pill edge labels avoiding nodes, container headers, badges, arrowheads, and sibling labels
- **Zero-Dependency Native Renderers**:
  - **Vector SVG**: Clean semantic layers, subtle ambient shadows, gradients, dot/blueprint/paper grids, 25 crisp 24×24 vector tech icons
  - **Pure-Rust HD PNG**: Analytical SDF rounded rects & shadows, scanline polygon AA, pure-Rust TrueType (`ttf`/`ttc` `glyf`) Latin + CJK outline rasterizer (with built-in geometric stroke fallback for fontless containers), and pure-Rust LZ77 + Fixed-Huffman DEFLATE encoder
  - **Terminal Unicode & ASCII**: 4-bit bitmask-resolved box-drawing junctions (`╭╮╰╯├┤┬┴┼▶▼`)
- **5 Curated Studio Themes**: `linear-dark`, `stripe-light`, `blueprint`, `notion`, `nord`
- **Drop-In Mermaid Compatibility**: Auto-detects `flowchart`/`graph`, `sequenceDiagram`, `stateDiagram-v2`, and `erDiagram`, plus lossless `rulen convert`
- **AI-Native Quality Loop**:
  - `rulen eval --autofix`: Scores exact geometric crossings, overlaps, edge-node hits, bends, and aspect ratio across multiple seeds and selects the highest-scoring layout automatically
  - `rulen mcp`: Slim stdio JSON-RPC 2.0 MCP server (`< 1,000` schema tokens) with 4 tools (`render_diagram`, `eval_layout`, `convert_mermaid`, `list_capabilities`)

---

## Quick Start

### Build (`release-lite` <= 950 KB)
```bash
cargo build --profile release-lite
ls -lh target/release-lite/rulen   # 653 KB!
```

### CLI Usage
```bash
# Render native .rulen or Mermaid .mmd to SVG, HD PNG (2x Retina), or Unicode terminal art
rulen render examples/01_cloud_microservices.rulen --autofix -o arch.svg
rulen render examples/01_cloud_microservices.rulen --autofix --theme stripe-light --scale 2.0 -o arch.png
rulen render examples/07_mermaid_compat.mmd --format unicode

# Quantitative layout evaluation & multi-seed auto-optimization
rulen eval examples/05_raft_consensus_fsm.rulen --autofix --json -o raft_best.png

# Migrate Mermaid to idiomatic native Rulen DSL
rulen convert examples/07_mermaid_compat.mmd -o migrated.rulen

# High-precision local throughput benchmark
rulen bench examples --iterations 100 --format svg

# Inspect themes & built-in icons
rulen themes
rulen icons
```

### Native `.rulen` DSL Example
```rulen
diagram: arch
direction: TB
theme: linear-dark
title: "Payments Core"

edge: "Cloudflare Edge" [icon=globe, sub="HTTP/3 QUIC", badge="CDN", tone=info]
group vpc "AWS VPC" [icon=cloud, badge="us-east-1", tone=primary] {
  api: "Payment API" [icon=server, sub="Rust · gRPC", tone=accent]
  db: "Ledger DB" [shape=cylinder, icon=db, sub="PostgreSQL 16", tone=success]
  mq: "Kafka Bus" [shape=queue, icon=queue, tone=warning]
}

edge -> api: "mTLS"
api -> db: "ACID Commit"
api -> mq: "PaymentSettled" [style=dashed, tone=warning]
```

### MCP Integration (`< 1,000` Tokens Schema)
```json
{
  "mcpServers": {
    "rulen": {
      "command": "/path/to/rulen",
      "args": ["mcp"]
    }
  }
}
```

---

## Workspace Architecture

| Crate | Responsibility | External Deps |
| :--- | :--- | :---: |
| `rulen-ast` | Unified IR, shapes, edges, ER/Sequence/Grid models, geometry & eval types | `0` |
| `rulen-theme` | 5 studio design-system themes + 25 shared 24×24 vector tech icons | `0` |
| `rulen-parse` | Native `.rulen` DSL parser, Mermaid subset parser & DSL formatter | `0` |
| `rulen-layout` | Sugiyama, Brandes-Köpf, nested containers, corridor router, Sequence/Grid, `eval --autofix` | `0` |
| `rulen-render` | Vector SVG, pure-Rust SDF/TrueType/DEFLATE HD PNG & bitmask Unicode/ASCII | `0` |
| `rulen-mcp` | Zero-dep JSON parser/serializer & slim `<1,000`-token MCP stdio server | `0` |
| `rulen-cli` | Fast single-binary CLI (`render`, `eval`, `convert`, `bench`, `mcp`) | `0` |
