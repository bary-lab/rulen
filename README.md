# `rulen`

[![CI](https://github.com/bary-lab/rulen/actions/workflows/ci.yml/badge.svg)](https://github.com/bary-lab/rulen/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/bary-lab/rulen?sort=semver)](https://github.com/bary-lab/rulen/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

**A sub-1MB (`946 KB`), zero-dependency, pure-Rust AI-native architecture, DevOps (`from-sql`/`from-compose`), diff & flowchart engine with built-in Browser Live Studio.**

```bash
# One-command SHA-256 verified install (macOS arm64 / Linux x86_64)
curl -fsSL https://raw.githubusercontent.com/bary-lab/rulen/main/install.sh | sh

# Windows x86_64 (PowerShell)
irm https://raw.githubusercontent.com/bary-lab/rulen/main/install.ps1 | iex
```

[中文文档](README_ZH.md) · [Benchmark Report](BENCHMARK_REPORT.md) · [Competitor Analysis](COMPETITOR_ANALYSIS.md) · [Iteration Log](ITERATION_LOG.md)

---

`rulen` compiles **4 auto-detected diagram dialects** (native `.rulen` DSL, **GitHub-grade Mermaid** `flowchart`/`sequence`/`state`/`er`/`classDiagram`/`timeline`/`gantt`/`mindmap`/`pie`/`quadrantChart` with full `classDef`/`class`/`:::cls`/`style`/`linkStyle`/`%%{init}%%`, **Graphviz `.dot`**, and **Structured JSON Graph IR**) plus **real-world DevOps sources (`from-sql` PostgreSQL/MySQL/SQLite DDL & `from-compose` Docker Compose YAML)** into **studio-grade vector SVGs**, **pure-Rust anti-aliased HD PNGs** (zero headless browser, zero Cairo/Pango, zero JVM — **2.19× faster than Graphviz C/Cairo**!), **interactive standalone HTML5 viewers**, **visual semantic architecture diffs (`rulen diff`)**, a **built-in split-pane Browser Live Studio (`rulen serve`)**, **Markdown fenced diagram batch extractor (`rulen extract`)**, **hand-drawn whiteboard `--sketch` art**, and **bitmask-resolved Unicode/ASCII terminal diagrams** — in **0.48 ms per SVG** from a single **946 KB** binary with **zero external dependencies**.

Built from the ground up for **modern AI coding agents**: its slim `<1,000`-token MCP stdio server returns **native multimodal `image/png` Base64 blocks** alongside quantitative layout scores so Vision agents can visually inspect and self-critique their own diagrams, accepts zero-syntax-error **Structured JSON IR**, auto-strips Markdown code fences, emits contextual self-healing parse hints, and ships a zero-dependency **`rulen-wasm`** crate for browser/edge embedding.

![rulen vs Graphviz dot vs Mermaid-CLI](renders/comparison_board.png)

## Why `rulen`?

| Metric *(Measured Locally on Apple Silicon)* | **`rulen v4.0` (`release-lite`)** | **Graphviz `dot 16.1.2`** | **Mermaid-CLI `12.2.0`** |
| :--- | :---: | :---: | :---: |
| **Total Install Footprint** | **`735 KB`** *(1 binary, 0 deps)* | `~157 MB` *(14+ C libs)* | `941.5 MB` *(Node + Chromium)* |
| **Cold CLI Spawn (1 SVG)** | **`3.76 ms`** | `58.54 ms` | `572.38 ms` |
| **Cold CLI Spawn (1 PNG)** | **`37.20 ms`** *(CJK+Latin)* / **`17.2 ms`** *(Latin)* | `81.54 ms` *(Cairo C)* | `591.23 ms` *(Headless Chrome)* |
| **Batch 100 SVGs (in-proc)** | **`51.03 ms`** wall (**`0.481 ms/fig`**) | `6,142.28 ms` | `55,696.82 ms`* |
| **Input Dialects** | **Native `.rulen` + GitHub Mermaid (`classDef`/`timeline`/`gantt`/`mindmap`/`pie`/`quadrantChart`/`classDiagram`) + Graphviz `.dot` + JSON IR** | `.dot` only | Mermaid only |
| **Default Aesthetics** | **6 themes + 36 icons + `--sketch` + `--legend` + halos** | 1995 monochrome boxes | Flat boxes + clipped headers |
| **AI / Vision Agent Loop** | **`<1,000`-tok MCP + Multimodal `image/png` + `prompts/get` + `eval --autofix`** | None | None |

---

## Sixteen Flagship Engineering Diagrams (Avg Score `97.6 / 100`, 14 of 16 at 0 Crossings)

![Sixteen Flagship Engineering Diagrams](renders/flagship_gallery.png)

1. **Cloud-Native Microservices** (`examples/01_cloud_microservices.rulen`) — 3-level nested VPC/EKS/Data clusters + crossing-aware router + halos, `linear-dark` (**98.0/100**, **0 crossings**!).
2. **Multi-Agent MCP Sequence** (`examples/02_multi_agent_mcp_sequence.rulen`) — `autonumber` 1–17, phase divider, dog-ear note, nested `loop`/`par`/`alt`, `stripe-light` (**98.8/100**, 0 crossings).
3. **GPU Real-Time Ray Tracing Pipeline** (`examples/03_gpu_raytracing_pipeline.rulen`) — Vulkan KHR RT DAG + ReSTIR temporal feedback loop, `blueprint` (**93.2/100**, 0 crossings).
4. **E-Commerce Core ER Schema** (`examples/04_ecommerce_er.rulen`) — 8 tables, **column-level `PK → FK` precision row ports + obstacle-clear orthogonal routing**, crow's-foot cardinality, `notion` (**99.3/100**, 0 crossings).
5. **Raft Consensus State Machine** (`examples/05_raft_consensus_fsm.rulen`) — Concentric rainbow back-edge arches + corner-extreme self-loops, `nord` (**93.8/100**, **0 crossings**!).
6. **Layered AI Platform Architecture** (`examples/06_layered_system_architecture.rulen`) — 5 editorial grid tiers with exact intra-tier permutation solver + crossing-aware corridors, `linear-dark` (**94.0/100**, 1 crossing).
7. **Disaggregated LLM Serving Cluster** (`examples/08_llm_inference_cluster.rulen`) — Prefill/Decode GPU pools + 400GbE RDMA KV fabric, `vercel-mono` (**93.4/100**, 0 crossings).
8. **Whiteboard Sketch Mode** (`examples/09_whiteboard_sketch_demo.rulen`) — Excalidraw-meets-Linear double-stroke organic ink, `notion` + `--sketch` (**100.0/100**, 0 crossings).
9. **GitHub Mermaid `classDef` + `style` + `linkStyle`** (`examples/12_mermaid_github_styled.mmd`) — Real-world `%%{init}%%`, `classDef`, `class`, inline `:::cls`, per-node `style`, dashed shapes & custom colored `linkStyle` arrows (**100.0/100**, 0 crossings).
10. **Mermaid `classDiagram` UML** (`examples/10_uml_class_architecture.mmd`) — Namespaces, stereotypes (`<<interface>>`, `<<service>>`), fields/methods, UML arrows (**100.0/100**, 0 crossings).
11. **Mermaid `gantt` Engineering Roadmap** (`examples/13_product_roadmap_gantt.mmd`) — Sections, `done`/`active`/`crit` status bars, milestones, calendar grid & `after` dependency connectors (**100.0/100**, 0 crossings).
12. **Mermaid `timeline` Architecture Evolution** (`examples/14_architecture_timeline.mmd`) — Section bands, chronological glowing spine, period badges & wrapped milestone cards (**100.0/100**, 0 crossings).
13. **Mermaid `mindmap` AI Capability Tree** (`examples/15_ai_platform_mindmap.mmd`) — Balanced bilateral radial layout, 6 distinct limb colors, `root((...))`/`(Rounded)`/`[Square]`/`((Circle))`/`))Bang((`/`)Cloud(` shapes & tapered cubic Bezier curves (**100.0/100**, 0 crossings).
14. **Drop-In Mermaid Flowchart** (`examples/07_mermaid_compat.mmd`) — Zero-migration Mermaid `flowchart` rendered across all 6 themes (**98.4/100**, 0 crossings).
15. **AI Structured JSON IR + Auto-Legend** (`examples/11_json_graph_agent.json`) — Zero-syntax-error LLM Structured Output JSON + frosted glass auto-legend bar (**97.4/100**, 0 crossings).
16. **Zero-Rewrite Graphviz `.dot` Drop-In** (`bench/microservices.dot`) — Legacy `digraph` + nested `subgraph cluster_*` upgraded directly to Linear Dark with auto icons/tones (**94.9/100**, 1 crossing).

---

## Key Capabilities

- **4 Auto-Detected Input Dialects (Zero Migration Friction)**:
  - **Native `.rulen` DSL**: Ultra-compact declarative syntax (`group`, `tier`, `entity`, `participant`, `autonumber`, `legend: auto`, `sketch: true`).
  - **GitHub-Grade Mermaid Compatibility (8 Dialects)**: Auto-detects `flowchart`/`graph` (full `classDef`, `class`, inline `:::cls`, per-node `style`, `linkStyle <idx|default>`, `%%{init:...}%%`, hex/`rgb()`/`rgba()`/named CSS colors & auto-contrast text), `sequenceDiagram` (`autonumber`), `stateDiagram-v2`, `erDiagram`, **`classDiagram`** (namespaces, stereotypes, UML arrows), **`timeline` / `gantt` roadmaps**, **`mindmap`** (balanced bilateral tree, 6 limb colors & cubic Bezier limbs), and **`pie` / `quadrantChart`** (studio donut charts & anti-overlap 4-quadrant matrices).
  - **Graphviz DOT Compatibility**: Direct drop-in parsing for `digraph`/`graph`, `rankdir`, nested `subgraph cluster_*`, node shapes, edge styles, `\n` subtitles, and automatic icon/tone enrichment.
  - **Structured JSON Graph IR**: Zero-dependency JSON graph schema built for LLM Structured Outputs — eliminates syntax errors completely.
  - **LLM-Forgiving Preprocessing**: Automatic Markdown code-fence (` ```rulen `, ` ```mermaid `, ` ```dot `, ` ```json `) & UTF-8 BOM stripping, plus contextual self-healing `ParseError` (`snippet` + actionable `hint`).
- **World-Class Layout & Crossing-Aware Orthogonal Routing**:
  - Sugiyama hierarchical pipeline (FAS cycle removal with `[*]` root pinning & solid-over-dashed weighting, span tightening, label-aware rank gaps, hierarchical prefix-barycenter cluster ordering, 4-pass Brandes-Köpf alignment, intra-cluster gap compaction).
  - Exact intra-tier permutation coordinate descent (`rulen-layout::grid`) for layered architecture grids.
  - Dedicated engines for **Sequence** (`autonumber`, `== Phase ==` dividers, folded dog-ear notes, nested fragments), **State**, **ER** (automatic monotonic column-level `PK → FK` row ports with strict non-endpoint obstacle clearance), **UML Class**, **`timeline` / `gantt` Roadmap**, and **Balanced Bilateral `mindmap`** diagrams.
  - **Crossing-aware corridor & horizontal-rail orthogonal router** scoring candidate corridors and rail offsets against previously routed edges (`93.2–100.0` across all 16 diagrams, avg `97.6/100`), container-border repulsion, concentric rainbow back-edges, corner-extreme self-loops, **surface-matched circuit-schematic overpass halos**, and zero-occlusion pill edge labels.
- **Five Zero-Dependency Native Renderers + Browser WASM**:
  - **Vector SVG**: Clean semantic layers, ambient shadows, gradients, dot/blueprint/paper grids, 36 crisp 24×24 vector tech icons, frosted glass auto-legend bar (`--legend`).
  - **Pure-Rust HD PNG**: Analytical SDF rounded rects & shadows, zero-`sqrt` axis-aligned lines, demand-paged TrueType (`ttf`/`ttc` `glyf`) Latin + CJK rasterizer with Format-0 pair kerning, and pure-Rust LZ77 + Fixed-Huffman DEFLATE encoder.
  - **Interactive Standalone HTML5 (`--format html`)**: Zero-CDN pan/zoom, live node search (`/`), click-to-inspect metadata & connection drawer, one-click SVG download.
  - **Whiteboard Sketch Mode (`--sketch`)**: Deterministic organic double-stroke ink borders & bowed connectors in both SVG and PNG.
  - **Terminal Unicode & ASCII**: 4-bit bitmask-resolved box-drawing junctions (`╭╮╰╯├┤┬┴┼▶▼`).
  - **`rulen-wasm`**: Zero-dependency `cdylib` C-ABI linear-memory WASM crate + 45-line ESM wrapper (`crates/rulen-wasm/rulen.mjs`) for browser, Obsidian, VS Code, and Edge Workers.
- **6 Curated Studio Themes**: `linear-dark`, `stripe-light`, `blueprint`, `notion`, `nord`, `vercel-mono`
- **Interactive Browser Live Studio & GitHub Markdown CI Automation**:
  - `rulen from-sql <schema.sql> [-o er.png|svg|html|rulen]`: Zero-dep PostgreSQL / MySQL / SQLite DDL parser auto-generating column-level `PK → FK` ER diagrams (`100.0/100` score on multi-tenant SaaS schemas) or canonical `.rulen` DSL (`--emit-rulen`).
  - `rulen from-compose <docker-compose.yml> [-o arch.png|svg|html|rulen]`: Zero-dep Docker Compose parser grouping services by `networks:`, auto-mapping images (`postgres`, `redis`, `kafka`, `minio`, `envoy`, `nginx`, `prometheus`, `grafana`, `rust`, `node`, `python`, …) to built-in vector icons & shapes, adding exposed port badges, and wiring `depends_on:` health links.
  - `rulen diff <old> <new> [-o diff.png|svg|html] [--json]`: Semantic architecture diff across any two diagrams (even cross-dialect `.rulen` vs Mermaid/DOT/JSON), highlighting `+` added (emerald), `-` removed (coral dashed), `~` modified (amber), muted unchanged topology, automatic Diff Legend, and structured `--json` diff report.
  - `rulen serve [file] [--port 4172]`: Pure-`std` zero-dep split-pane browser IDE with live auto-dialect editing, sub-2ms SVG preview, live 6-theme switcher, `--sketch`/`--autofix`/`--legend` toggles, live quantitative layout score pill, auto file-change hot reload, and 1-click SVG / HD PNG / HTML5 download.
  - `rulen extract <file.md> --out <dir> [--format svg|png] [--manifest json]`: Scans Markdown fenced `mermaid`, `dot`/`graphviz`, and `rulen` blocks into numbered/slugged assets with structured JSON manifest and resilient per-block error reporting.
- **AI-Native Multimodal Closed Loop**:
  - `rulen mcp`: Slim `<1,000`-token stdio JSON-RPC 2.0 MCP server exposing `render_diagram` (returning **native multimodal `image/png` Base64 blocks** alongside JSON layout eval!), `eval_layout`, `convert_mermaid`, `list_capabilities`, plus `prompts/list` & `prompts/get` (`rulen_syntax_guide`, ~250 tokens).
  - `rulen guide`: Instant ~250-token LLM cheat-sheet for system prompts or CLI agents.
  - `rulen watch` & `rulen eval --autofix`: Sub-5ms hot-reload + multi-seed geometric optimization.

---

## Quick Start

### One-Command Verified Install ([GitHub Releases](https://github.com/bary-lab/rulen/releases))
Prebuilt sub-1MB binaries + `SHA256SUMS.txt` are published for macOS (`arm64`), Linux (`x86_64`), and Windows (`x86_64`):

```bash
# macOS (Apple Silicon) & Linux (x86_64) — verifies SHA256SUMS.txt automatically
curl -fsSL https://raw.githubusercontent.com/bary-lab/rulen/main/install.sh | sh
```

```powershell
# Windows (x86_64 PowerShell) — verifies SHA-256 via Get-FileHash automatically
irm https://raw.githubusercontent.com/bary-lab/rulen/main/install.ps1 | iex
```

### Build from Source (`release-lite` < 1 MB)
```bash
cargo build --profile release-lite -p rulen-cli
ls -lh target/release-lite/rulen   # 946 KB (969,232 B)!
```

### CLI Usage
```bash
# Auto-generate studio ER diagrams from SQL DDL (PostgreSQL / MySQL / SQLite) or Docker Compose YAML
rulen from-sql examples/19_saas_billing_schema.sql --scale 2.0 -o billing_er.png
rulen from-compose examples/20_microservices_compose.yml --scale 2.0 -o compose_arch.png
rulen from-compose docker-compose.yml --emit-rulen -o stack.rulen

# Semantic visual architecture diff + structured JSON report (even across dialects!)
rulen diff examples/16_arch_v1.rulen examples/16_arch_v2.rulen --json -o arch_diff.png

# Launch zero-dep split-pane Browser Live Studio IDE (live preview, 6 themes, sketch, 1-click SVG/PNG/HTML)
rulen serve examples/15_ai_platform_mindmap.mmd --port 4172

# Auto-extract & compile every fenced mermaid / dot / rulen block in a Markdown spec with JSON manifest
rulen extract docs/architecture.md --out docs/diagrams --format svg --manifest json

# Render .rulen, GitHub Mermaid (8 dialects incl. pie & quadrantChart), Graphviz .dot, or JSON IR
rulen render examples/01_cloud_microservices.rulen --autofix -o arch.svg
rulen render examples/12_mermaid_github_styled.mmd --autofix --scale 2.0 -o styled_mermaid.png
rulen render examples/13_product_roadmap_gantt.mmd --scale 2.0 -o roadmap_gantt.png
rulen render examples/14_architecture_timeline.mmd --scale 2.0 -o timeline.png
rulen render examples/15_ai_platform_mindmap.mmd --scale 2.0 -o mindmap.png
rulen render examples/17_mermaid_quadrant.mmd --scale 2.0 -o quadrant.png
rulen render examples/18_mermaid_pie.mmd --scale 2.0 -o pie.png
rulen render bench/microservices.dot --autofix --theme linear-dark --scale 2.0 -o dot_upgraded.png
rulen render examples/10_uml_class_architecture.mmd --autofix -o uml.png
rulen render examples/11_json_graph_agent.json --autofix --legend -o ai_pipeline.png
rulen render examples/01_cloud_microservices.rulen --autofix -o interactive.html
rulen render examples/09_whiteboard_sketch_demo.rulen --sketch -o sketch.png
rulen render examples/07_mermaid_compat.mmd --format unicode

# Pipe stdin & stream raw PNG or SVG directly to stdout (-o -)
cat examples/11_json_graph_agent.json | rulen render - --format png -o - > out.png

# Live hot-reload authoring (re-renders in < 5 ms on every file save)
rulen watch examples/01_cloud_microservices.rulen -o preview.html --autofix

# Quantitative layout evaluation & multi-seed auto-optimization
rulen eval examples/05_raft_consensus_fsm.rulen --autofix --json -o raft_best.png

# Convert Mermaid / DOT / JSON into idiomatic native Rulen DSL
rulen convert bench/microservices.dot -o migrated.rulen

# Compact ~250-token AI prompt guide, benchmark & discovery
rulen guide
rulen bench examples --iterations 100 --format svg
rulen themes
rulen icons
```

### MCP Integration (`< 1,000` Tokens + Multimodal `image/png` + `prompts/get`)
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
| `rulen-ast` | Unified IR, shapes, edges, ER/Sequence/Grid/Legend models, geometry & eval types | `0` |
| `rulen-theme` | 6 studio design-system themes + 36 shared 24×24 vector tech icons | `0` |
| `rulen-parse` | Native `.rulen`, Mermaid (incl. `classDiagram`), Graphviz `.dot`, JSON IR, fence stripping & DSL formatter | `0` |
| `rulen-layout` | Sugiyama, Brandes-Köpf, nested containers, ER column ports, crossing-aware corridor router, Sequence/Grid, `eval --autofix` | `0` |
| `rulen-render` | Vector SVG, pure-Rust SDF/TrueType+Kern/DEFLATE HD PNG, auto-legend, `--sketch`, standalone HTML5 & Unicode/ASCII | `0` |
| `rulen-mcp` | Zero-dep JSON, Base64 multimodal `image/png` encoder, `prompts/get` syntax guide & `<1,000`-token MCP stdio server | `0` |
| `rulen-cli` | Fast single-binary CLI (`render`, `from-sql`, `from-compose`, `diff`, `serve`, `extract`, `watch`, `eval`, `convert`, `bench`, `guide`, `mcp`, `themes`, `icons`) | `0` |
| `rulen-wasm` | Zero-dep `cdylib` C-ABI linear-memory WASM bindings + ESM wrapper (`rulen.mjs`) for browser/edge embedding | `0` |
