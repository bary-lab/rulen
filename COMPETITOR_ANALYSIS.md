# Competitor Analysis: Architecture & Flowchart Diagram Engines

> Research baseline for **`rulen`** — a sub-1MB (`<= 950 KB`), pure-Rust, zero-dependency modern architecture & flowchart engine.

---

## 1. Executive Comparison Matrix

| Engine | Core Stack | Install / Binary Footprint | Cold Start (CLI SVG) | Layout Algorithm | Orthogonal Routing | Deep Nested Containers | Default Aesthetics | Native HD PNG (No Browser) | AI / MCP Native |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Graphviz (`dot`/`neato`)** | C + libgvc/cairo/pango | ~15–45 MB (shared libs) | 50–80 ms | Sugiyama (`dot`), Spring (`neato`/`sfdp`) | `splines=ortho` fragile; frequent loops/fallbacks | `subgraph cluster_*` rigid; cross-cluster distortion | 1990s academic boxes; Times Roman; zero shadow/polish | Via Cairo/Pango C libs | No |
| **PlantUML** | Java (JVM) + Graphviz | ~150–300 MB (JRE + JAR + dot) | 600–1,800 ms | Delegates structural graphs to `dot`; custom Sequence | Inherits Graphviz limitations | Packages/rectangles clip borders & bleed edges | Dated yellow/maroon UML defaults; heavy `skinparam` boilerplate | Via Java AWT/Batik | No |
| **Mermaid / `mermaid-cli`** | Node.js + Puppeteer + Chromium | **350–600+ MB** | **350–1,200 ms** | Dagre (default), ELK (partial/opt-in) | Weak in Dagre (diagonal/curved slicing through boxes) | `subgraph` clips titles; breaks at 3+ nesting levels | Flat boxes, cramped spacing, inconsistent themes | Requires headless Chromium (often fails on complex 2× PNG) | Partial third-party wrappers |
| **D2 (Terrastruct)** | Go + Dagre/ELK/TALA | ~20–50 MB binary (+ Playwright for PNG) | 18–115 ms (SVG); 300–400 ms (PNG) | Dagre / ELK / proprietary TALA | Strong (especially with ELK/TALA) | Excellent native hierarchical syntax | Clean modern look; commercial TALA gated behind license | Requires Playwright/headless browser | No native slim MCP |
| **ELK (Eclipse Layout Kernel)** | Java / JS (`elkjs`) | Library only (~2–15 MB) | Runtime-dependent | ELK Layered (industry benchmark) | Best-in-class orthogonal + port constraints | First-class compound graphs | None (layout coordinates only; no renderer/DSL) | No | No |
| **Pikchr** | C (single file) | ~200 KB (C lib) | < 5 ms | **Manual relative constraints only** (no auto-layout) | Manual explicit coordinates | Manual boxes | Technical monochrome line drawings | No (SVG only) | No |
| **Kroki** | Java (Vert.x) + Docker companions | **1.1+ GB** (container stack) | Network hop + JVM/Chromium | Meta-gateway wrapping PlantUML/Mermaid/Graphviz/D2 | Inherited from backends | Inherited from backends | Inherited from backends | Via companion containers | No |
| **Excalidraw** | TypeScript + React Canvas | 200–500 MB (headless export) | 500–1,500 ms | Manual drag-and-drop (no deterministic auto-layout) | Manual elbow arrows | Manual frames | Beloved hand-drawn aesthetic, poor for automated CI/architecture-as-code | Via Puppeteer/Node | No |
| **Existing Rust Projects** (`flowmaid`, `ferrigura`, `kadro`, `oxdraw`, `pikru`, `rust-sugiyama`, `lini`) | Rust (often `resvg` + `clap` + `serde` + `taffy` / `petgraph`) | Typically **4–18 MB** (with `resvg`/`fontdb`) or SVG-only | 2–20 ms | Partial Sugiyama, Flexbox (`taffy`), or Dagre ports | Often straight/cubic lines or partial orthogonal | Frequently weak on 3+ nested clusters | Varies; rarely covers full Arch + Sequence + State + ER + Grid + HD PNG + MCP under 1 MB | Usually needs `resvg` (+3–8 MB) or SVG-only | Rarely native slim MCP |
| **`rulen` (Target)** | **Pure `std` Rust (0 external deps)** | **`<= 950 KB`** (`release-lite`) | **< 5 ms** | Full Sugiyama + Compound Clusters + Brandes-Köpf + Dedicated Sequence/State/ER/Grid | **Rounded orthogonal obstacle-avoiding + port sorting + parallel channel nudging** | **Arbitrary depth bottom-up cluster bounds + header clearance** | **5 studio themes (Linear Dark, Stripe Light, Blueprint, Notion, Nord) + 25 vector tech icons + shadows** | **Built-in pure-Rust AA rasterizer + TTF/TTC `glyf` + DEFLATE PNG** | **Built-in `<1,000` token MCP stdio + `eval --autofix`** |

---

## 2. Deep-Dive on Industry Pain Points

### 2.1 Layout Crossings & Global Instability
- **Graphviz (`dot`) & Dagre (Mermaid)**: Single-pass heuristic ordering often gets stuck in local minima on cyclic or dense microservice graphs, producing avoidable edge crossings. Adding one edge can completely reshuffle horizontal positions.
- **`rulen` Solution**: Multi-sweep weighted barycenter + median + adjacent-pair transpose crossing minimization, **plus** a quantitative `eval --autofix` multi-seed optimizer that evaluates N candidate layouts in milliseconds and deterministically selects the highest-scoring graph (fewest crossings, zero overlaps, balanced aspect ratio).

### 2.2 Orthogonal Routing & Edge-Label Occlusion
- **Graphviz**: `splines=ortho` lacks robust edge-label placement (often emitting warnings or detaching labels far from edges) and occasionally falls back or produces meandering detours.
- **Mermaid (Dagre)**: Draws curved/diagonal paths that routinely cut straight through adjacent cards or collide with other edge labels.
- **`rulen` Solution**:
  1. Sort source/target ports along card perimeters by opposing coordinate to eliminate port-exit crossings.
  2. Assign dedicated orthogonal routing channels so parallel/multi-edges never merge into a single ambiguous wire.
  3. Check every orthogonal segment against non-endpoint obstacle boxes and detour cleanly around obstacles.
  4. Render rounded Bezier fillets (`r = 8–10px`) at 90° turns for modern clarity.
  5. Place edge labels inside subtle pill badges on the longest clear segment, followed by iterative 2D AABB collision nudging against all nodes, container headers, arrowheads, and sibling labels.

### 2.3 Nested Containers (Cluster / VPC / Subgraph)
- **Mermaid & PlantUML**: Subgraphs frequently clip their own title text against top-row child nodes, fail to maintain contiguous visual grouping when outside edges attach to inner nodes, and collapse on 3–5 levels of nesting (e.g., `Cloud -> Region -> VPC -> Cluster -> Namespace`).
- **`rulen` Solution**: Cluster-aware Sugiyama ordering (preserving visual contiguity per container), bottom-up recursive bounding-box calculation with explicit header height reservation, generous inner breathing margins, distinct nested surface tints, and clean container title badges.

### 2.4 Default Visual Aesthetics
- **Graphviz / PlantUML / Mermaid**: Require extensive boilerplate (`node [shape=box, style="rounded,filled", fontname="Inter"]`, `skinparam`, `classDef`) just to escape 1990s visual defaults, and still lack modern design-system polish (micro-elevation shadows, subtle dot-grid canvases, unified iconography, typographic hierarchy with title + subtitle + pill badges).
- **`rulen` Solution**: "Zero-config studio aesthetics" out of the box — rounded cards with subtle vertical surface gradients, soft ambient shadows, crisp hairline borders, 25 built-in minimalist vector tech icons (`db`, `cache`, `queue`, `server`, `gpu`, `llm`, `browser`, `cloud`, `lock`, `k8s`, etc.), and 5 curated design-system themes (`linear-dark`, `stripe-light`, `blueprint`, `notion`, `nord`).

### 2.5 Binary Size, Cold Start & PNG Rasterization Bloat
- **Mermaid-CLI**: Shipping Node.js + Puppeteer + Chromium (~400–600 MB) and paying 400 ms+ per cold start solely to draw boxes and arrows is an architectural absurdity in CI/CD, developer CLIs, and AI coding agent loops.
- **D2 / Rust+resvg**: Even compiled tools balloon to 10–50 MB once Playwright, `resvg`/`tiny-skia`, `fontdb`, `clap`, and `serde` are pulled in.
- **`rulen` Solution**: Zero external dependencies — pure `std` Rust workspace with hand-crafted DSL/Mermaid parsers, compact vector icon primitives, a ~500-line pure-Rust TrueType (`ttf`/`ttc` `glyf`) outline loader + analytical anti-aliased scanline rasterizer (automatically tapping system Latin + CJK fonts with a built-in geometric vector fallback for fontless containers), and a compact pure-Rust DEFLATE/PNG encoder. Result: **< 950 KB** single binary, **< 5 ms** render latency, zero external runtimes.

### 2.6 AI-Agent & Programmatic Feedback Loop
- Existing tools are "fire-and-forget": an LLM emits diagram text with no quantitative signal about whether edges cross, labels collide, or the aspect ratio became an unreadable 10:1 ribbon.
- **`rulen` Solution**: Built-in `rulen eval --autofix` computes exact geometric quality metrics (0–100 score, crossing count, overlap counts, edge-through-node count, aspect ratio) and optimizes automatically; `rulen mcp` exposes a slim stdio MCP server (`< 1,000` schema tokens) so AI agents can render, score, convert Mermaid, and auto-fix diagrams in one tight loop.

---

## 3. Naming Decision

After checking existing ecosystems (confirming collisions for `tect`, `trazo`, `kadro`, `stria`, `trama`, `oriel`, `plint`, `miter`, `vernier`, `lintel`, `cadre`, `lini`), we selected **`rulen`**:
- Short (5 letters), crisp, easy to type (`rulen render`, `rulen eval --autofix`, `rulen mcp`).
- Evokes **ruling pen + clean lines + deterministic layout rules**.
- Zero collision with existing diagramming/flowchart engines on GitHub or crates.io.
