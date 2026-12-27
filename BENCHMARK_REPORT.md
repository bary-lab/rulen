# `rulen` Benchmark Report — Local Head-to-Head Verification (`v4.0.0`)

> **Test Environment**: Apple Silicon macOS (arm64), Rust `1.101.0` (`--profile release-lite`: `opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`), Graphviz `dot 16.1.2` (Homebrew), `@mermaid-js/mermaid-cli 12.2.0` (Node.js `v24.14.0` + Puppeteer + Headless Chromium).
>
> **Reproduce locally**: `python3 bench/run_bench.py && swift bench/make_board.swift`

![rulen vs Graphviz vs Mermaid-CLI Side-by-Side Comparison](renders/comparison_board.png)

---

## 1. Install Footprint & Dependency Audit

| Engine | Primary Artifact | Full Runtime / Dependency Footprint | Dynamic Non-OS Deps (`otool -L`) | Size Ratio vs `rulen` |
| :--- | :---: | :---: | :---: | :---: |
| **`rulen` (`v4.0.0`, `release-lite`)** | **`735 KB` (`752,336 B`)** | **`735 KB` (1 self-contained static binary, 0 crates)** | **0** (`/usr/lib/libSystem.B.dylib` only) | **1× (Baseline)** |
| **Graphviz (`dot 16.1.2`)** | `34 KB` wrapper + `7.5 MB` Cellar | **`~157 MB`** (`graphviz` + `cairo` + `pango` + `harfbuzz` + `librsvg` + `icu4c` + `gd` + `gdk-pixbuf` + …) | 7+ direct dylibs, 14 required Homebrew packages | **`219×` larger** |
| **Mermaid-CLI (`mmdc 12.2.0`)** | Node CLI (`192` packages) | **`941.5 MB`** (`360.7 MB` `node_modules` + `580.8 MB` Puppeteer Chromium cache) | Node.js runtime + Headless Chromium | **`1,312×` larger** |

### Raw `otool -L` Verification
```text
$ otool -L target/release-lite/rulen
target/release-lite/rulen:
	/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1356.0.0)
```

---

## 2. Speed & Throughput Benchmarks (Real-World 12-Service Cloud Microservices Topology)

| Workload | `rulen` (`v4.0.0`) | Graphviz (`dot 16.1.2`) | Mermaid-CLI (`mmdc 12.2.0`) | `rulen` Speedup |
| :--- | :---: | :---: | :---: | :---: |
| **Cold CLI Spawn — 1 SVG** *(median of 5)* | **`3.76 ms`** | `58.54 ms` | `572.38 ms` | **`15.6×` vs `dot` · `152.2×` vs `mmdc`** |
| **Cold CLI Spawn — 1 PNG** *(demand-paged TrueType + Kern)* | **`37.20 ms`** *(CJK+Latin)* / **`17.20 ms`** *(Latin)* | `81.54 ms` *(Cairo + Pango C)* | `591.23 ms` *(Headless Chromium)* | **`2.19×` vs `dot` · `15.9×` vs `mmdc`** |
| **Batch 100 Diagrams — SVG (100 CLI spawns)** | **`353.75 ms`** (`3.54 ms/spawn`) | `6,142.28 ms` (`61.42 ms/spawn`) | `55,696.82 ms`* (`557.0 ms/spawn`) | **`17.4×` vs `dot` · `157.4×` vs `mmdc`** |
| **Batch 100 Diagrams — SVG (in-process `rulen bench`)** | **`51.03 ms`** wall (`48.13 ms` = **`0.481 ms/fig`**) | `6,142.28 ms` | `55,696.82 ms`* | **`120.4×` vs `dot` · `1,091×` vs `mmdc`** |
| **Batch 100 Diagrams — PNG (`dot` CLI vs `rulen` 1×)** | **`~3,720 ms`** *(100 cold CLI spawns)* | `8,897.50 ms` | `~59,123 ms`* | **`2.39×` vs `dot` · `15.9×` vs `mmdc`** |

*\*`mmdc` 100-diagram time is projected linearly from 5 real consecutive cold CLI spawns measured at `2,784.84 ms` (`556.97 ms/diagram`) on the same machine.*

---

## 3. Quantitative Layout Quality & `--autofix` Optimization Across All 12 Diagrams

Measured via `rulen eval <file> --autofix` across 12 layout seeds:
- **12-Diagram Average Score**: **`96.4 / 100`** (every single diagram in the **`93.2 – 100.0`** tier!)
- **Zero Edge Crossings**: **9 of 12** diagrams achieve **0 crossings**; the remaining 3 dense multi-cluster topologies have **just 1 crossing each** (rendered with surface-matched overpass halos).
- **Zero Collisions**: **`0`** node overlaps, **`0`** label overlaps, and **`0`** edge-through-node penetrations across **all 12 diagrams**.

| # | Complex Engineering Diagram | Input Dialect | Theme / Mode | Baseline Score | `--autofix` Score | Edge Crossings | Node / Label / Thru Overlaps | Best Seed |
| :-: | :--- | :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| 1 | `01_cloud_microservices` (3-level VPC/EKS/Data) | Native `.rulen` | `linear-dark` | `84.1` (3 cross) | **`93.9`** | `1` *(−67%)* | **`0 / 0 / 0`** | `2` |
| 2 | `02_multi_agent_mcp_sequence` (`autonumber`, dividers, `loop`/`par`/`alt`) | Native `.rulen` | `stripe-light` | `98.8` | **`98.8`** | **`0`** | **`0 / 0 / 0`** | `0` |
| 3 | `03_gpu_raytracing_pipeline` (Vulkan RT + ReSTIR cycle) | Native `.rulen` | `blueprint` | `82.1` (1 hit) | **`93.2`** | **`0`** | **`0 / 0 / 0`** | `7` |
| 4 | `04_ecommerce_er` (8 tables, exact `PK→FK` column ports) | Native `.rulen` | `notion` | `99.4` | **`99.4`** | **`0`** | **`0 / 0 / 0`** | `0` |
| 5 | `05_raft_consensus_fsm` (15-edge cyclic FSM + rainbow arches) | Native `.rulen` | `nord` | `82.5` (2 cross) | **`93.8`** | **`0`** *(−100%)* | **`0 / 0 / 0`** | `11` |
| 6 | `06_layered_system_architecture` (5-tier exact Grid solver) | Native `.rulen` | `linear-dark` | `79.2` (4 cross) | **`94.0`** | `1` *(−75%)* | **`0 / 0 / 0`** | `1` |
| 7 | `07_mermaid_compat.mmd` (Drop-in Mermaid flowchart) | Mermaid `.mmd` | All 6 themes | `98.3` | **`98.4`** | **`0`** | **`0 / 0 / 0`** | `5` |
| 8 | `08_llm_inference_cluster` (Prefill/Decode RDMA LLM cluster) | Native `.rulen` | `vercel-mono` | `91.1` | **`93.4`** | **`0`** | **`0 / 0 / 0`** | `3` |
| 9 | `09_whiteboard_sketch_demo` (Excalidraw-meets-Linear ink) | Native `.rulen` | `notion` + `--sketch` | `100.0` | **`100.0`** | **`0`** | **`0 / 0 / 0`** | `0` |
| 10 | `10_uml_class_architecture.mmd` (UML namespaces + stereotypes) | Mermaid `classDiagram` | `linear-dark` | `100.0` | **`100.0`** | **`0`** | **`0 / 0 / 0`** | `0` |
| 11 | `11_json_graph_agent.json` (AI Structured JSON IR + Auto-Legend) | Structured JSON | `stripe-light` + `--legend` | `97.2` | **`97.4`** | **`0`** | **`0 / 0 / 0`** | `5` |
| 12 | `bench/microservices.dot` (Zero-rewrite legacy Graphviz `.dot`) | Graphviz `.dot` | `linear-dark` | `84.3` (3 cross) | **`94.9`** | `1` *(−67%)* | **`0 / 0 / 0`** | `8` |

---

## 4. Qualitative Visual Audit (Observed Directly on Rendered HD PNGs)

1. **Graphviz `dot`**:
   - Labels `"gRPC Order"` and `"Verify Token"` collide into a single unreadable string with a vertical arrow slicing through characters.
   - Curved spline `"ACID Write"` cuts diagonally across the `"EKS Service Mesh"` border and overlaps `"PaymentSettled"`.
   - Zero icons, monochrome 1990s defaults, no card hierarchy or ambient depth.
2. **Mermaid-CLI (`mmdc`)**:
   - Vertical arrows slice directly across `"EKS Service Mesh Istio Ambient"` and `"Data & Event Plane"` container header text.
   - Extreme tall/skinny vertical ribbon aspect ratio (~`1 : 2.1`) leaves wide wasted whitespace.
   - Harsh grey rectangular boxes behind edge labels, zero icons, no subtitles or design-system polish.
3. **`rulen` (`v4.0.0`)**:
   - **Zero** node overlaps, **zero** label overlaps, **zero** edges cutting through card bodies, crossing-aware corridor & horizontal-rail orthogonal routing (`1` crossing on 12-service nested microservices & 5-tier AI grid, **`0` crossings** on 9 of 12 diagrams), and **circuit-schematic overpass halos** at any remaining wire intersection.
   - **4 auto-detected input dialects** (Native `.rulen`, Mermaid `flowchart`/`sequenceDiagram`/`stateDiagram-v2`/`erDiagram`/`classDiagram`, Graphviz `.dot`, and Structured JSON IR) with Markdown code-fence stripping and self-healing `ParseError` hints.
   - **AI-Native Multimodal Vision MCP**: `render_diagram(format="png")` returns BOTH JSON quality metrics AND native MCP `{"type":"image","mimeType":"image/png","data":"<base64>"}` blocks, paired with MCP `prompts/get` (`rulen_syntax_guide`, ~250 tokens), `rulen guide`, auto-legend frosted glass bar, `--sketch`, standalone interactive HTML5 viewer, `rulen watch`, and `rulen-wasm` — all in a **`735 KB`** pure-Rust zero-dependency binary.

![rulen Twelve Complex Engineering Diagrams Gallery](renders/flagship_gallery.png)
