# `rulen`

**A sub-1MB (`702 KB`), zero-dependency, pure-Rust modern architecture & flowchart engine.**

[中文文档](README_ZH.md) · [Benchmark Report](BENCHMARK_REPORT.md) · [Competitor Analysis](COMPETITOR_ANALYSIS.md) · [Iteration Log](ITERATION_LOG.md)

---

`rulen` compiles concise text diagrams (native `.rulen` DSL or drop-in Mermaid) into **studio-grade vector SVGs**, **pure-Rust anti-aliased HD PNGs** (zero headless browser, zero Cairo/Pango, zero JVM — **2.15× faster than Graphviz C/Cairo**!), **interactive standalone HTML5 viewers** (pan/zoom, search, node inspector), **hand-drawn whiteboard `--sketch` art**, and **bitmask-resolved Unicode/ASCII terminal diagrams** — in **0.47 ms per SVG** from a single **702 KB** binary with **zero external dependencies**.

![rulen vs Graphviz dot vs Mermaid-CLI](renders/comparison_board.png)

## Why `rulen`?

| Metric *(Measured Locally on Apple Silicon)* | **`rulen v3.1` (`release-lite`)** | **Graphviz `dot 16.1.2`** | **Mermaid-CLI `12.2.0`** |
| :--- | :---: | :---: | :---: |
| **Total Install Footprint** | **`702 KB`** *(1 binary, 0 deps)* | `~157 MB` *(14+ C libs)* | `941.5 MB` *(Node + Chromium)* |
| **Cold CLI Spawn (1 SVG)** | **`3.20 ms`** | `54.81 ms` | `492.88 ms` |
| **Cold CLI Spawn (1 PNG)** | **`35.99 ms`** *(CJK+Latin)* / **`17.3 ms`** *(Latin)* | `77.46 ms` *(Cairo C)* | `542.19 ms` *(Headless Chrome)* |
| **Batch 100 SVGs (in-proc)** | **`47.38 ms`** (**`0.474 ms/fig`**) | `6,297.03 ms` | `52,954.58 ms`* |
| **Default Aesthetics** | **6 studio themes + 36 icons + `--sketch` + halos** | 1995 monochrome boxes | Flat boxes + clipped headers |
| **AI / MCP Native** | **Built-in `<1,000` token stdio MCP + `eval --autofix`** | None | None |

---

## Nine Complex Real-World Engineering Diagrams (Avg Score `95.1 / 100`)

![Nine Complex Real-World Engineering Diagrams](renders/flagship_gallery.png)

1. **Cloud-Native Microservices** (`examples/01_cloud_microservices.rulen`) — 3-level nested VPC/EKS/Data clusters + circuit halos, `linear-dark` (**89.6/100**, 2 crossings).
2. **Multi-Agent MCP Sequence** (`examples/02_multi_agent_mcp_sequence.rulen`) — `autonumber` 1–17, phase divider, dog-ear note, nested `loop`/`par`/`alt`, `stripe-light` (**98.8/100**, 0 crossings).
3. **GPU Real-Time Ray Tracing Pipeline** (`examples/03_gpu_raytracing_pipeline.rulen`) — Vulkan KHR RT DAG + ReSTIR temporal feedback loop, `blueprint` (**92.8/100**, 0 crossings).
4. **E-Commerce Core ER Schema** (`examples/04_ecommerce_er.rulen`) — 8 tables, **column-level `PK → FK` precision row ports**, crow's-foot cardinality, `notion` (**99.4/100**, 0 crossings).
5. **Raft Consensus State Machine** (`examples/05_raft_consensus_fsm.rulen`) — Concentric rainbow back-edge arches + corner-extreme self-loops, `nord` (**93.8/100**, **0 crossings**!).
6. **Layered AI Platform Architecture** (`examples/06_layered_system_architecture.rulen`) — 5 editorial grid tiers with exact intra-tier permutation solver + overpass halos, `linear-dark` (**89.3/100**).
7. **Disaggregated LLM Serving Cluster** (`examples/08_llm_inference_cluster.rulen`) — Prefill/Decode GPU pools + 400GbE RDMA KV fabric, `vercel-mono` (**93.4/100**, 0 crossings).
8. **Whiteboard Sketch Mode** (`examples/09_whiteboard_sketch_demo.rulen`) — Excalidraw-meets-Linear double-stroke organic ink, `notion` + `--sketch` (**100.0/100**, 0 crossings).
9. **Drop-In Mermaid Compatibility** (`examples/07_mermaid_compat.mmd`) — Zero-migration Mermaid `flowchart` rendered across all 6 themes (**98.4/100**, 0 crossings).

---

## Key Capabilities

- **World-Class Sugiyama + Compound + Grid Layout Suite**:
  - Eades-Lin-Smyth FAS cycle removal with `[*]` entry-root pinning & solid-over-dashed request-flow priority
  - Optimal rank assignment, span tightening, label-aware inter-rank gap expansion, and intra-cluster void compaction
  - Hierarchical prefix-barycenter crossing minimization + 4-pass Brandes-Köpf balanced coordinate alignment
  - Exact intra-tier permutation coordinate descent (`rulen-layout::grid`) for layered architecture grids
  - Arbitrary-depth nested containers (`group` / `subgraph` / `vpc` / `tier`) with bottom-up bounds & foreground frosted header pills
  - Dedicated engines for **Sequence** (`autonumber`, `== Phase ==` dividers, folded dog-ear notes, nested `alt`/`opt`/`loop`/`par`), **State**, **ER** (automatic monotonic column-level `PK → FK` row ports), and **Architecture Grid** diagrams
- **Obstacle-Avoiding Orthogonal Routing & Zero-Occlusion Labels**:
  - Sorted non-crossing perimeter ports with exact attachment on diamonds, circles, hexagons, cylinders, tables, and slanted queues
  - Container-border repulsion, shortest-Manhattan corridor selection, concentric rainbow back-edges, corner-extreme self-loops, and **surface-matched circuit-schematic overpass halos** at wire intersections
  - Branch-smart floating pill edge labels avoiding nodes, container headers, badges, arrowheads, container borders, and sibling wires
- **Five Zero-Dependency Native Renderers**:
  - **Vector SVG**: Clean semantic layers, subtle ambient shadows, gradients, dot/blueprint/paper grids, 36 crisp 24×24 vector tech icons
  - **Pure-Rust HD PNG**: Analytical SDF rounded rects & shadows, zero-`sqrt` axis-aligned lines, demand-paged TrueType (`ttf`/`ttc` `glyf`) Latin + CJK outline rasterizer with Format-0 pair kerning (and built-in geometric stroke fallback for fontless containers), and pure-Rust LZ77 + Fixed-Huffman DEFLATE encoder
  - **Interactive Standalone HTML5 (`--format html`)**: Zero-CDN pan/zoom, live node search (`/`), click-to-inspect metadata & connection drawer, one-click SVG download
  - **Whiteboard Sketch Mode (`--sketch`)**: Deterministic organic double-stroke ink borders & bowed connectors in both SVG and PNG
  - **Terminal Unicode & ASCII**: 4-bit bitmask-resolved box-drawing junctions (`╭╮╰╯├┤┬┴┼▶▼`)
- **6 Curated Studio Themes**: `linear-dark`, `stripe-light`, `blueprint`, `notion`, `nord`, `vercel-mono`
- **Drop-In Mermaid Compatibility**: Auto-detects `flowchart`/`graph` (including `classDef`, `class`, `style` hex colors), `sequenceDiagram` (`autonumber`), `stateDiagram-v2`, and `erDiagram`, plus lossless `rulen convert`
- **Live Dev & AI-Native Quality Loop**:
  - `rulen watch <input> -o <output>`: Sub-5ms hot-reload authoring loop
  - `rulen eval --autofix`: Multi-profile geometric quality scorer & automatic seed optimizer
  - `rulen mcp`: Slim stdio JSON-RPC 2.0 MCP server (`< 1,000` schema tokens) exposing `render_diagram`, `eval_layout`, `convert_mermaid`, and `list_capabilities`

---

## Quick Start

### Build (`release-lite` <= 950 KB)
```bash
cargo build --profile release-lite
ls -lh target/release-lite/rulen   # 702 KB!
```

### CLI Usage
```bash
# Render native .rulen or Mermaid .mmd to SVG, 2x HD PNG, interactive HTML5, or Unicode terminal art
rulen render examples/01_cloud_microservices.rulen --autofix -o arch.svg
rulen render examples/08_llm_inference_cluster.rulen --autofix --theme vercel-mono --scale 2.0 -o llm.png
rulen render examples/01_cloud_microservices.rulen --autofix -o interactive.html
rulen render examples/09_whiteboard_sketch_demo.rulen --sketch -o sketch.png
rulen render examples/07_mermaid_compat.mmd --format unicode

# Live hot-reload authoring (re-renders in < 5 ms on every file save)
rulen watch examples/01_cloud_microservices.rulen -o preview.html --autofix

# Quantitative layout evaluation & multi-seed auto-optimization
rulen eval examples/05_raft_consensus_fsm.rulen --autofix --json -o raft_best.png

# Migrate Mermaid to idiomatic native Rulen DSL
rulen convert examples/07_mermaid_compat.mmd -o migrated.rulen

# Local throughput benchmark & discovery
rulen bench examples --iterations 100 --format svg
rulen themes
rulen icons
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
| `rulen-theme` | 6 studio design-system themes + 36 shared 24×24 vector tech icons | `0` |
| `rulen-parse` | Native `.rulen` DSL parser, Mermaid subset parser & DSL formatter | `0` |
| `rulen-layout` | Sugiyama, Brandes-Köpf, nested containers, ER column ports, corridor router, Sequence/Grid, `eval --autofix` | `0` |
| `rulen-render` | Vector SVG, pure-Rust SDF/TrueType+Kern/DEFLATE HD PNG, `--sketch`, standalone HTML5 & bitmask Unicode/ASCII | `0` |
| `rulen-mcp` | Zero-dep JSON parser/serializer & slim `<1,000`-token MCP stdio server | `0` |
| `rulen-cli` | Fast single-binary CLI (`render`, `watch`, `eval`, `convert`, `bench`, `mcp`) | `0` |
